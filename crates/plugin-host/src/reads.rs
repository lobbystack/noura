//! What a running plugin has read of the workspace, which tells whether a
//! change to the files can concern it.

use std::{
    collections::{BTreeSet, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
};

use parking_lot::Mutex;

/// What a plugin has read since it started. It only grows, since a plugin
/// may keep anything it read, and it holds what other plugins' commands
/// read to answer it.
#[derive(Debug, Default)]
pub struct Reads(Mutex<Noted>);

#[derive(Debug, Default, Clone)]
struct Noted {
    /// It read the links between all files, which any text can change.
    everything: bool,
    /// It listed the files, or followed or wrote a link, which depends on
    /// what every file is called.
    names: bool,
    /// It read chats, Orbs or their runs, some of whose files no listing
    /// shows.
    ai: bool,
    /// The object types it listed.
    types: BTreeSet<String>,
    /// The paths and object IDs it read, hashed. Two that share a hash
    /// only cost a redraw.
    items: HashSet<u64>,
    /// The day it was when it last read the clock.
    day: Option<String>,
    /// Something it asked for failed, so what it shows may be an error.
    failed: bool,
}

/// One file or folder that changed, with what it was before or is now.
#[derive(Debug, Clone, Copy)]
pub struct ChangedFile<'a> {
    pub path: &'a str,
    pub object_id: Option<&'a str>,
    pub object_type: Option<&'a str>,
    /// It appeared, went away, or became another object, rather than only
    /// getting other text.
    pub renamed: bool,
}

/// The types of the objects chats and Orbs live in.
const AI_TYPES: [&str; 4] = crate::SERVICE_WRITTEN_TYPES;

fn hash(item: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    item.hash(&mut hasher);
    hasher.finish()
}

impl Reads {
    pub(crate) fn note_everything(&self) {
        self.0.lock().everything = true;
    }

    pub(crate) fn note_names(&self) {
        self.0.lock().names = true;
    }

    pub(crate) fn note_ai(&self) {
        self.0.lock().ai = true;
    }

    pub(crate) fn note_type(&self, object_type: &str) {
        let mut noted = self.0.lock();
        if !noted.types.contains(object_type) {
            noted.types.insert(object_type.to_owned());
        }
    }

    /// Note a read of the file or object at `item`, a path or an ID.
    pub(crate) fn note_item(&self, item: &str) {
        self.0.lock().items.insert(hash(item));
    }

    pub(crate) fn note_day(&self, day: String) {
        self.0.lock().day = Some(day);
    }

    pub(crate) fn note_failure(&self) {
        self.0.lock().failed = true;
    }

    /// Whether something the plugin asked for failed since the last call.
    pub fn take_failure(&self) -> bool {
        std::mem::take(&mut self.0.lock().failed)
    }

    /// Note all that `other` read, which answered this plugin.
    pub(crate) fn absorb(&self, other: &Self) {
        let other = other.0.lock().clone();
        let mut noted = self.0.lock();
        noted.everything |= other.everything;
        noted.names |= other.names;
        noted.ai |= other.ai;
        noted.types.extend(other.types);
        noted.items.extend(other.items);
    }

    /// Whether the plugin read nothing a change to the files can change.
    pub fn is_empty(&self) -> bool {
        let noted = self.0.lock();
        !(noted.everything || noted.names || noted.ai)
            && noted.types.is_empty()
            && noted.items.is_empty()
    }

    /// Whether the plugin read the clock on another day than `today`.
    pub fn is_from_another_day(&self, today: &str) -> bool {
        self.0.lock().day.as_deref().is_some_and(|day| day != today)
    }

    /// Whether what the plugin read may differ after `file` changed.
    pub fn concern(&self, file: ChangedFile<'_>) -> bool {
        let noted = self.0.lock();
        noted.everything
            || ((noted.names || noted.ai) && file.renamed)
            || file.object_type.is_some_and(|object_type| {
                noted.types.contains(object_type) || (noted.ai && AI_TYPES.contains(&object_type))
            })
            || noted.items.contains(&hash(file.path))
            || file
                .object_id
                .is_some_and(|id| noted.items.contains(&hash(id)))
    }

    /// Whether what the plugin read may differ after a change to a file no
    /// listing tells about, at `path` when a report names it.
    pub fn concern_unlisted(&self, path: Option<&str>) -> bool {
        let noted = self.0.lock();
        noted.everything
            || noted.ai
            || match path {
                Some(path) => noted.items.contains(&hash(path)),
                None => !noted.items.is_empty(),
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: ChangedFile<'_> = ChangedFile {
        path: "Notes/Plan.md",
        object_id: Some("note_1"),
        object_type: Some("note"),
        renamed: false,
    };

    #[test]
    fn a_change_concerns_only_what_was_read() {
        let changed = |note: fn(&Reads), file| {
            let reads = Reads::default();
            assert!(reads.is_empty() && !reads.concern(file));
            note(&reads);
            assert!(!reads.is_empty());
            reads.concern(file)
        };
        let renamed = ChangedFile {
            renamed: true,
            ..NOTE
        };
        let chat = ChangedFile {
            object_type: Some("chat"),
            ..NOTE
        };
        assert!(changed(Reads::note_everything, NOTE));
        assert!(!changed(Reads::note_names, NOTE));
        assert!(changed(Reads::note_names, renamed));
        assert!(!changed(Reads::note_ai, NOTE));
        assert!(changed(Reads::note_ai, renamed));
        assert!(changed(Reads::note_ai, chat));
        assert!(changed(|reads| reads.note_type("note"), NOTE));
        assert!(!changed(|reads| reads.note_type("task"), NOTE));
        assert!(changed(|reads| reads.note_item("Notes/Plan.md"), NOTE));
        assert!(changed(|reads| reads.note_item("note_1"), NOTE));
        assert!(!changed(|reads| reads.note_item("note_2"), renamed));
    }

    #[test]
    fn a_file_no_listing_shows_concerns_who_read_it_and_the_ai() {
        let reads = Reads::default();
        reads.note_names();
        reads.note_type("task");
        assert!(!reads.concern_unlisted(None));
        reads.note_item("data.csv");
        assert!(reads.concern_unlisted(None));
        assert!(reads.concern_unlisted(Some("data.csv")));
        assert!(!reads.concern_unlisted(Some("other.csv")));
        let ai = Reads::default();
        ai.note_ai();
        assert!(ai.concern_unlisted(Some(".noura/x")));
    }

    #[test]
    fn a_plugin_depends_on_what_answered_it_read() {
        let (caller, callee) = (Reads::default(), Reads::default());
        callee.note_type("note");
        callee.note_day("2026-10-01".to_owned());
        caller.absorb(&callee);
        assert!(caller.concern(NOTE));
        assert!(!caller.is_from_another_day("2026-10-02"));
        assert!(callee.is_from_another_day("2026-10-02"));
        assert!(!callee.is_from_another_day("2026-10-01"));
    }
}

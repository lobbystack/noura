//! What the windows and the sync thread say to each other about text-mode
//! notes (docs/workspace-format/sync-v2.md §22, §23). A window asks for a
//! note's document on its first edit and sends its selection; the sync
//! thread answers with the document and the collaborators' cursors. Neither
//! side waits for the other.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use collab_sandbox::SandboxDocument;
use collab_sandbox::op::{Op, three_way};
use editor_core::text_mode::{CollabDocument, Moment, Utf16Splice};
use sync_protocol::crypto::hash;
use sync_protocol::types::{Digest, Id};

use crate::sync::workspace::WorkspaceSync;
use crate::sync::workspace::presence::{Cursor, SelectionRange};
use crate::sync::workspace::text::{Entered, LeftNote};

/// How long a note that couldn't enter text mode waits before an edit asks
/// again.
const ASK_AGAIN: Duration = Duration::from_secs(2);

/// How long a document that waits for its window holds back the note's
/// ordinary saves. A window that shows the note takes it within a frame or
/// a few turns of the sync thread. After that the saves go on without it,
/// and one that meets a conflict says so.
const HOLDS_SAVES: Duration = Duration::from_secs(10);

/// Whether a note that stayed out of text mode is due another try.
fn asks_again((entered, at): &(Entered, Instant)) -> bool {
    *entered == Entered::NotYet && at.elapsed() >= ASK_AGAIN
}

/// The sync client's side of a test's document.
#[cfg(feature = "test-hooks")]
pub type TestNote = collab_sandbox::SharedNote;

/// A note's document, on its way to the editor.
pub struct TextDocument {
    /// The note.
    pub rid: Id,
    document: SandboxDocument,
    /// The text the document opened on.
    opened: String,
    /// The text the document's changes apply to.
    text: String,
    /// The files the document's merged changes replaced: an editor that
    /// loaded one is only behind.
    replaced: BTreeSet<Digest>,
    /// When the document was ready.
    since: Instant,
}

impl std::fmt::Debug for TextDocument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextDocument")
            .field("rid", &self.rid)
            .finish_non_exhaustive()
    }
}

impl TextDocument {
    fn new(rid: Id, document: SandboxDocument, text: String) -> Self {
        Self {
            rid,
            document,
            opened: text.clone(),
            text,
            replaced: BTreeSet::new(),
            since: Instant::now(),
        }
    }

    /// Brings [`Self::text`] up to what the document merged.
    fn read_changes(&mut self) {
        for change in self.document.take_changes() {
            match change.apply(&self.text) {
                Ok(text) => self.text = text,
                // The editor's side went apart from the document, so the
                // next turn of the sync client takes it out of text mode.
                Err(_) => break,
            }
        }
    }

    /// Whether the document may take over from `base`, the text the editor
    /// last loaded, out of `file`. A save of yours that landed after the
    /// document opened isn't in it until the sync client reads the file:
    /// until then the difference looks like someone deleting what you
    /// typed. A text the document has since moved on from is fine: what you
    /// typed on it merges.
    fn takes_over_from(&mut self, base: &str, file: &str) -> bool {
        self.read_changes();
        self.opened == base || self.text == base || self.replaced.contains(&hash(file.as_bytes()))
    }

    /// The document, caught up with the editor. `base` is the text the
    /// editor last loaded and `shown` what it holds now, so your edits are
    /// the difference between them. They go to the document on top of what
    /// it merged since `base`, and the editor takes what the document holds
    /// beyond `base` on its first poll.
    pub fn catch_up(mut self, base: &str, shown: &str) -> Box<dyn CollabDocument> {
        self.read_changes();
        match three_way(base, shown, &self.text) {
            Ok((mine, theirs)) => {
                let mine = splices(&mine);
                if !mine.is_empty() {
                    self.document.edit(mine, true);
                }
                Box::new(Caught {
                    document: self.document,
                    first: splices(&theirs),
                })
            }
            Err(_) => Box::new(self.document),
        }
    }
}

fn splices(op: &Op) -> Vec<Utf16Splice> {
    op.splices()
        .into_iter()
        .map(|splice| Utf16Splice {
            start: splice.start as usize,
            removed: splice.removed as usize,
            inserted: splice.inserted,
        })
        .collect()
}

/// A document whose first poll carries what the editor hasn't shown yet.
struct Caught {
    document: SandboxDocument,
    first: Vec<Utf16Splice>,
}

impl CollabDocument for Caught {
    fn set_waker(&mut self, wake: Arc<dyn Fn() + Send + Sync>) {
        self.document.set_waker(wake);
    }

    fn edit(&mut self, splices: Vec<Utf16Splice>, undoable: bool) {
        self.document.edit(splices, undoable);
    }

    fn undo(&mut self) {
        self.document.undo();
    }

    fn redo(&mut self) {
        self.document.redo();
    }

    fn can_undo(&self) -> bool {
        self.document.can_undo()
    }

    fn can_redo(&self) -> bool {
        self.document.can_redo()
    }

    fn select(&mut self, anchor: usize, caret: usize) {
        self.document.select(anchor, caret);
    }

    fn place(&self, index: usize, moment: Moment) -> Option<usize> {
        self.document.place(index, moment)
    }

    fn poll(&mut self) -> Vec<Utf16Splice> {
        let mut changes = std::mem::take(&mut self.first);
        changes.extend(self.document.poll());
        changes
    }
}

#[derive(Default)]
struct Waiting {
    /// Notes a window asked for, which enter text mode.
    opening: Vec<String>,
    /// Notes the sync thread took from `opening` and hasn't answered yet.
    answering: Vec<String>,
    /// Each asked note's file as the editor loaded it, before the edit
    /// that asked, by path.
    loaded: BTreeMap<String, Vec<u8>>,
    /// Notes a window shows, whose documents it takes if they have one.
    attaching: Vec<String>,
    /// Documents that wait for their window, by the path asked for.
    ready: BTreeMap<String, TextDocument>,
    /// Paths whose note stays outside text mode for now, and since when.
    refused: BTreeMap<String, (Entered, Instant)>,
    /// Documents that stopped taking the windows' edits.
    left: BTreeMap<Id, LeftNote>,
    /// Notes the windows let go of.
    closing: Vec<Id>,
    /// Paths no window shows any more, whose documents nobody will take.
    forgotten: Vec<String>,
    /// Each open note's selections, and whether you're typing.
    selections: BTreeMap<Id, (Vec<SelectionRange>, bool)>,
    /// Each open note's collaborators, as of the last turn.
    cursors: BTreeMap<Id, Vec<Cursor>>,
}

/// The two sides' shared state. Every lock lasts only as long as a copy.
#[derive(Default)]
pub struct TextBridge {
    waiting: Mutex<Waiting>,
    wake: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// Wakes the windows when the sync thread has news for them: a note
    /// left its document, a document is ready, or the collaborators'
    /// cursors moved.
    wake_windows: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// Whether a sync thread answers the windows' requests: the open
    /// workspace syncs.
    served: AtomicBool,
}

impl std::fmt::Debug for TextBridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TextBridge")
    }
}

impl TextBridge {
    fn waiting(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Calls `wake` when a window needs the sync thread.
    pub fn set_wake(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        *self.wake.lock().unwrap_or_else(PoisonError::into_inner) = Some(wake);
    }

    fn wake(&self) {
        let wake = self
            .wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    /// Calls `wake` when the windows have news from the sync thread.
    pub fn set_window_wake(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        *self
            .wake_windows
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(wake);
    }

    fn wake_windows(&self) {
        let wake = self
            .wake_windows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    /// Asks for the document of the note at `path`, which you just edited.
    /// A note that stayed out of text mode isn't asked for again until
    /// [`Self::ask_again`], or a moment later when it may have changed.
    pub fn open(&self, path: &str) {
        self.ask(path, None);
    }

    /// [`Self::open`] from the editor, which loaded the file as `loaded`
    /// before the edit. The note enters from those bytes when they are its
    /// base and your save reached the file before the sync thread answered.
    pub fn open_from(&self, path: &str, loaded: &[u8]) {
        self.ask(path, Some(loaded));
    }

    fn ask(&self, path: &str, loaded: Option<&[u8]>) {
        let mut waiting = self.waiting();
        if let Some(loaded) = loaded {
            // The first edit's: a save since may have changed the file.
            waiting
                .loaded
                .entry(path.to_owned())
                .or_insert_with(|| loaded.to_vec());
        }
        if waiting
            .refused
            .get(path)
            .is_some_and(|(entered, at)| *entered != Entered::Never && at.elapsed() >= ASK_AGAIN)
        {
            waiting.refused.remove(path);
        }
        let asked = waiting.opening.iter().any(|p| p == path)
            || waiting.ready.contains_key(path)
            || waiting.refused.contains_key(path);
        if asked {
            return;
        }
        waiting.opening.push(path.to_owned());
        drop(waiting);
        self.wake();
    }

    /// Asks for the document of the note at `path` if the note is in text
    /// mode: a window shows it, and cursors and edits reach it from there.
    pub fn attach(&self, path: &str) {
        let mut waiting = self.waiting();
        if !waiting.attaching.iter().any(|p| p == path) {
            waiting.attaching.push(path.to_owned());
        }
        drop(waiting);
        self.wake();
    }

    /// What ended the window's hold on the document of `rid`, when it did.
    pub fn take_left(&self, rid: &Id) -> Option<LeftNote> {
        self.waiting().left.remove(rid)
    }

    /// The document of the note at `path`, once it's ready to take over
    /// from `base`, the text the editor last loaded, out of `file`.
    pub fn take_document(&self, path: &str, base: &str, file: &str) -> Option<TextDocument> {
        let mut waiting = self.waiting();
        if !waiting.ready.get_mut(path)?.takes_over_from(base, file) {
            return None;
        }
        waiting.ready.remove(path)
    }

    /// Whether a document waits for the note at `path`.
    pub fn is_ready(&self, path: &str) -> bool {
        self.waiting().ready.contains_key(path)
    }

    /// Whether the document that waits at `path` holds another text than
    /// `base`, the one the editor last loaded.
    pub fn is_ahead(&self, path: &str, base: &str) -> bool {
        self.waiting().ready.get_mut(path).is_some_and(|document| {
            document.read_changes();
            document.text != base
        })
    }

    /// Whether a sync thread answers the windows' requests from now on.
    pub fn set_served(&self, served: bool) {
        self.served.store(served, Ordering::Relaxed);
    }

    /// Whether the window's request for the document of the note at
    /// `path` waits for the sync thread's answer, or for the window to take
    /// it, for [`HOLDS_SAVES`] at most. Without a sync thread, nothing
    /// answers.
    pub fn answering(&self, path: &str) -> bool {
        if !self.served.load(Ordering::Relaxed) {
            return false;
        }
        let waiting = self.waiting();
        waiting.opening.iter().any(|p| p == path)
            || waiting.answering.iter().any(|p| p == path)
            || waiting
                .ready
                .get(path)
                .is_some_and(|document| document.since.elapsed() < HOLDS_SAVES)
    }

    /// Whether a window waits for the sync thread.
    pub fn has_work(&self) -> bool {
        let waiting = self.waiting();
        !waiting.opening.is_empty()
            || !waiting.attaching.is_empty()
            || !waiting.closing.is_empty()
            || !waiting.forgotten.is_empty()
            || waiting.refused.values().any(asks_again)
    }

    /// When the next note that stayed out of text mode for now is due
    /// another try, so the sync thread's wait can end by then.
    pub fn next_ask_again(&self) -> Option<Instant> {
        self.waiting()
            .refused
            .values()
            .filter(|(entered, _)| *entered == Entered::NotYet)
            .map(|(_, at)| *at + ASK_AGAIN)
            .min()
    }

    /// The note's file changed, so a note that stayed out of text mode
    /// because sync hadn't captured an edit asks again now, and any other
    /// asks at the next edit.
    pub fn ask_again(&self, path: &str) {
        let mut waiting = self.waiting();
        let refused = waiting.refused.remove(path);
        if matches!(refused, Some((Entered::NotYet, _)))
            && !waiting.opening.iter().any(|p| p == path)
        {
            waiting.opening.push(path.to_owned());
            drop(waiting);
            self.wake();
        }
    }

    /// The window let go of the note.
    pub fn close(&self, rid: Id) {
        let mut waiting = self.waiting();
        waiting.closing.push(rid);
        waiting.left.remove(&rid);
        waiting.selections.remove(&rid);
        waiting.cursors.remove(&rid);
        drop(waiting);
        self.wake();
    }

    /// The window stopped showing the note at `path`: its tab closed, or
    /// its file moved. A document on its way there closes on the sync
    /// thread's next turn, which also catches one that turn was opening.
    pub fn forget(&self, path: &str) {
        let mut waiting = self.waiting();
        waiting.opening.retain(|p| p != path);
        waiting.attaching.retain(|p| p != path);
        waiting.refused.remove(path);
        waiting.loaded.remove(path);
        waiting.forgotten.push(path.to_owned());
        drop(waiting);
        self.wake();
    }

    /// Your selections in the note, in UTF-16 offsets.
    pub fn set_selections(&self, rid: Id, ranges: Vec<SelectionRange>, typing: bool) {
        let mut waiting = self.waiting();
        let selection = (ranges, typing);
        if waiting.selections.get(&rid) != Some(&selection) {
            waiting.selections.insert(rid, selection);
        }
    }

    /// The collaborators' cursors in the note.
    pub fn cursors(&self, rid: &Id) -> Vec<Cursor> {
        let now = Instant::now();
        let cursors = self.waiting().cursors.get(rid).cloned();
        let cursors = cursors.into_iter().flatten();
        cursors.filter_map(|cursor| cursor.as_of(now)).collect()
    }

    /// Hands the note's document to the window that asked, or remembers
    /// why it stays out of text mode.
    fn open_note(&self, sync: &mut WorkspaceSync, path: String) {
        let loaded = self.waiting().loaded.get(&path).cloned();
        let answer = sync.open_text_at(&path, loaded.as_deref());
        if matches!(answer, Ok((Entered::Yes | Entered::Never, _))) {
            self.waiting().loaded.remove(&path);
        }
        match answer {
            Ok((Entered::Yes, Some((document, text)))) => {
                let Some(rid) = sync.rid_at(&path) else {
                    return;
                };
                let mut document = TextDocument::new(rid, document, text);
                document.replaced.extend(sync.replaced_text(&rid));
                let mut waiting = self.waiting();
                // An older document's end isn't this one's.
                waiting.left.remove(&rid);
                waiting.ready.insert(path, document);
                drop(waiting);
                self.wake_windows();
            }
            // Another window holds the document: its edits reach the note,
            // and this one saves its own.
            Ok((Entered::Yes, None)) => {}
            Ok((entered, _)) => {
                self.waiting()
                    .refused
                    .insert(path, (entered, Instant::now()));
            }
            Err(error) => {
                tracing::warn!(kind = ?error.code(), "a note's document didn't open");
                self.waiting()
                    .refused
                    .insert(path, (Entered::NotYet, Instant::now()));
            }
        }
    }

    /// Tells the windows of documents that stopped taking their edits.
    pub fn release(&self, left: Vec<LeftNote>) {
        if !left.is_empty() {
            let mut waiting = self.waiting();
            for note in left {
                // A window that hasn't taken the document never needs to
                // leave it.
                let unclaimed = waiting
                    .ready
                    .iter()
                    .find(|(_, document)| document.rid == note.rid)
                    .map(|(path, _)| path.clone());
                match unclaimed {
                    Some(path) => {
                        waiting.ready.remove(&path);
                    }
                    None => {
                        waiting.left.insert(note.rid, note);
                    }
                }
            }
            drop(waiting);
            self.wake();
            self.wake_windows();
        }
    }

    /// The sync thread's turn: lets go of the notes the windows closed,
    /// opens what they asked for, tells them of documents that ended,
    /// passes on selections and collects cursors.
    pub fn serve(&self, sync: &mut WorkspaceSync) {
        let (attaching, opening, closing, selections) = {
            let mut waiting = self.waiting();
            // A note that waited for sync to capture your edit needs no
            // further edit to go live.
            let again: Vec<String> = waiting
                .refused
                .iter()
                .filter(|(_, refusal)| asks_again(refusal))
                .map(|(path, _)| path.clone())
                .collect();
            for path in again {
                waiting.refused.remove(&path);
                waiting.opening.push(path);
            }
            for path in std::mem::take(&mut waiting.forgotten) {
                if let Some(document) = waiting.ready.remove(&path) {
                    waiting.closing.push(document.rid);
                }
            }
            let opening = std::mem::take(&mut waiting.opening);
            waiting.answering.clone_from(&opening);
            (
                std::mem::take(&mut waiting.attaching),
                opening,
                std::mem::take(&mut waiting.closing),
                waiting.selections.clone(),
            )
        };
        for rid in closing {
            if let Err(error) = sync.close_text_note(rid) {
                tracing::warn!(kind = ?error.code(), "a note's document didn't close");
            }
        }
        for path in attaching {
            if sync
                .rid_at(&path)
                .is_some_and(|rid| sync.in_text_mode(&rid))
            {
                self.open_note(sync, path);
            }
        }
        for path in opening {
            if sync.signs_text_at(&path) {
                self.open_note(sync, path.clone());
            } else {
                // Your edit saves to the file, where it waits.
                self.waiting()
                    .refused
                    .insert(path.clone(), (Entered::NotYet, Instant::now()));
            }
            self.waiting().answering.retain(|p| *p != path);
        }
        self.release(sync.take_left_notes());
        // A save of yours that landed while a document waits is in it once
        // merged changes replaced that file too.
        for document in self.waiting().ready.values_mut() {
            document.replaced.extend(sync.replaced_text(&document.rid));
        }
        let now = Instant::now();
        let mut cursors = BTreeMap::new();
        let mut open: BTreeSet<Id> = sync.text_open_notes().into_iter().collect();
        open.extend(selections.keys().copied());
        for rid in open {
            if let Some((ranges, typing)) = selections.get(&rid) {
                sync.set_note_selections(rid, ranges.clone(), *typing);
            }
            cursors.insert(rid, sync.note_cursors(rid, now));
        }
        let changed = {
            let mut waiting = self.waiting();
            let changed = waiting.cursors != cursors;
            waiting.cursors = cursors;
            changed
        };
        if changed {
            self.wake();
            self.wake_windows();
        }
    }

    /// A document for a note, as the sync thread would hand a window one,
    /// with the sync client's side of it.
    #[cfg(feature = "test-hooks")]
    pub fn document_for_testing(rid: Id, text: &str) -> (TextDocument, collab_sandbox::SharedNote) {
        use collab_sandbox::{Backend, NoteHandle, Sandbox};
        let sandbox = Sandbox::new(Backend::default_for_host()).expect("the sandbox compiles");
        let first = sandbox.first_document(text).expect("a first document");
        let mut load = 0;
        let ids: collab_sandbox::ClientIds = Box::new(move || {
            load += 1;
            Some((1 << 29) + load)
        });
        let (handle, text) = NoteHandle::open(&sandbox, vec![first], ids).expect("the note opens");
        let shared = handle.shared();
        (
            TextDocument::new(rid, SandboxDocument::new(handle), text),
            shared,
        )
    }

    /// Hands the window that asked for the note at `path` its document.
    #[cfg(feature = "test-hooks")]
    pub fn deliver_for_testing(&self, path: &str, document: TextDocument) {
        self.waiting().ready.insert(path.to_owned(), document);
    }

    /// The notes windows asked to open since the last call.
    #[cfg(feature = "test-hooks")]
    pub fn take_opening_for_testing(&self) -> Vec<String> {
        let mut waiting = self.waiting();
        let mut paths = std::mem::take(&mut waiting.opening);
        paths.append(&mut waiting.attaching);
        paths
    }

    /// The paths windows stopped showing since the last call.
    #[cfg(feature = "test-hooks")]
    pub fn take_forgotten_for_testing(&self) -> Vec<String> {
        std::mem::take(&mut self.waiting().forgotten)
    }

    /// Ends a window's hold on a document, as the sync thread would.
    #[cfg(feature = "test-hooks")]
    pub fn leave_for_testing(&self, note: LeftNote) {
        self.waiting().left.insert(note.rid, note);
    }

    /// Sets the collaborators' cursors a window shows.
    #[cfg(feature = "test-hooks")]
    pub fn set_cursors_for_testing(&self, rid: Id, cursors: Vec<Cursor>) {
        self.waiting().cursors.insert(rid, cursors);
    }
}

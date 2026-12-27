//! Notes open in the editor: what each note's tab shows, the saves that
//! bring its edits to disk, its properties and its name, and the guard that
//! saves notes before a tab, the window, the workspace or the app closes.

#![allow(
    clippy::result_large_err,
    reason = "saves pass on local-core's structured CoreError, as local-core returns it"
)]

use std::{
    collections::{HashMap, VecDeque},
    ops::Range,
    time::{Duration, Instant},
};

use super::{
    App, Change, Job,
    plugins::{AGAIN_TIMEOUT, Sent, TYPING_TIMEOUT},
};
use crate::{
    AppError, TabId,
    files::remap,
    links::NoteLinks,
    notes::{
        ConflictChoice, Finished, NoteSession, NoteSync, SaveEffect, SaveEvent, SaveProblem, Write,
        opens_in_editor, write_typed,
    },
};

/// How long the notes may take to save when the app ends without asking,
/// as when the system quits Noura at logout.
const EXIT_SAVE_TIMEOUT: Duration = Duration::from_secs(5);

/// Something that waits for open notes to save before it happens.
#[derive(Clone)]
pub(super) enum Leave {
    /// Close these tabs. A tab you close while another waits joins it.
    CloseTabs(Vec<TabId>),
    CloseWindow,
    /// A quit or a switch to another workspace, which closes every
    /// window, or a restart to update: each window saves its notes for the
    /// departure `round`, and the window that asked does `then` once all
    /// of them have. The other windows have no `then`.
    Depart {
        round: u64,
        then: Option<Departure>,
    },
}

/// What a departure does once every window's notes are on disk.
#[derive(Clone)]
pub(super) enum Departure {
    Quit,
    /// Open another workspace, or create one.
    Open(Job),
    /// Install the downloaded update and restart.
    Restart,
}

/// The leave waiting for notes to save, and the prompt once a save failed,
/// with the tab of the note it names.
pub(super) struct Leaving {
    action: Leave,
    prompt: Option<(TabId, UnsavedPrompt)>,
    /// What plugins have to answer before they saved what you still typed in
    /// their fields. Nothing closes until they do, or until `typing_until`.
    typing: Vec<Sent>,
    /// When this leave stops waiting for plugins, from the first time it
    /// does.
    typing_until: Option<Instant>,
}

/// What Noura asks when a note couldn't save before a tab, the window, the
/// workspace or the app closed. Nothing closes until you choose Try again,
/// Keep editing or Discard changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsavedPrompt {
    pub title: String,
    pub message: String,
}

impl App {
    /// The note open in the tab `tab`, when the tab shows a Markdown file
    /// Noura could read.
    pub fn note(&self, tab: TabId) -> Option<&NoteSession> {
        self.notes.sessions.get(&tab)
    }

    /// What the links and embeds in the note in the tab `tab` lead to, for
    /// its editor to ask as it draws them.
    pub fn note_links(&self, tab: TabId) -> Option<NoteLinks> {
        let note = self.notes.sessions.get(&tab)?;
        self.links_from(note.relative_path())
    }

    /// What links written in the file at `source` lead to.
    pub(crate) fn links_from(&self, source: &str) -> Option<NoteLinks> {
        let workspace = self.workspace.as_ref()?;
        Some(NoteLinks::new(
            source,
            self.session.link_files.clone(),
            workspace.shared_engine(),
            self.session.remote_images.clone(),
        ))
    }

    /// Let remote images load from this computer, so tests can serve them
    /// from a local server.
    #[cfg(feature = "test-hooks")]
    pub fn allow_loopback_images_for_testing(&self) {
        self.session.remote_images.allow_loopback();
    }

    /// Why the Markdown file in the tab `tab` couldn't open in the editor.
    pub fn note_unreadable(&self, tab: TabId) -> Option<&AppError> {
        self.notes.unreadable.get(&tab)
    }

    /// The editor in the tab `tab` holds `text` at buffer version
    /// `version`, as of `at`. The first edit keeps a preview tab open, and
    /// a save follows once typing pauses.
    pub fn edit_note(&mut self, tab: TabId, version: usize, text: &str, at: Instant) {
        let Some(session) = self.notes.sessions.get_mut(&tab) else {
            return;
        };
        if let Some(workspace) = &self.workspace {
            session.types_here(workspace.engine());
        }
        let effects = session.step(SaveEvent::Edited { version, text }, at);
        if has(&effects, |effect| matches!(effect, SaveEffect::Edited)) {
            self.session
                .ai
                .note_typed(self.key, session.relative_path());
            self.ask_for_document(tab);
            self.keep_tab(tab);
            self.listeners.emit(Change::Note);
            self.edited_while_leaving();
        }
    }

    /// Where the note in `tab` stands with its document, once the windows
    /// reach one: an edit asks for it, and it arrives through
    /// [`Self::take_note_document`].
    fn ask_for_document(&self, tab: TabId) {
        let Some(bridge) = self.text_bridge() else {
            return;
        };
        if let Some(workspace) = &self.workspace
            && let Some(session) = self.notes.sessions.get(&tab)
            && session.may_enter_text_mode()
            && !session.typed_for_fewer(workspace.engine())
        {
            bridge.open_from(session.relative_path(), session.loaded_file().as_bytes());
        }
    }

    /// The document of the note in `tab`, once it arrived, caught up with
    /// `shown`, the editor's text. The editor takes the note's edits from
    /// here on, and the note's file follows the document. The window calls
    /// this each time it shows the note.
    pub fn take_note_document(
        &mut self,
        tab: TabId,
        shown: &str,
    ) -> Option<Box<dyn editor_core::text_mode::CollabDocument>> {
        let document = self.arrived_document(tab, shown);
        if document.is_none()
            && let Some(session) = self.notes.sessions.get_mut(&tab)
        {
            session.note_compared();
        }
        document
    }

    fn arrived_document(
        &mut self,
        tab: TabId,
        shown: &str,
    ) -> Option<Box<dyn editor_core::text_mode::CollabDocument>> {
        let bridge = self.text_bridge()?;
        let engine = self.workspace.as_deref()?.shared_engine();
        let closing = self.unsaved_prompt().is_some();
        let session = self.notes.sessions.get_mut(&tab)?;
        if session.text_mode().is_some() {
            return None;
        }
        if session.take_attach() {
            bridge.attach(session.relative_path());
        }
        // A save on its way already writes your edits to the file.
        if session.is_saving() {
            return None;
        }
        // You're answering which version to keep.
        if session.is_comparing() || (closing && session.conflict().is_some()) {
            return None;
        }
        if !bridge.is_ready(session.relative_path()) {
            return None;
        }
        // What you typed waits for your answer in the file.
        if session.typed_for_fewer(&engine) {
            return None;
        }
        let base = session.loaded_text().to_owned();
        // Sync hasn't read the file you saved, so the document would take
        // what the save brought back out again.
        if bridge.is_ahead(session.relative_path(), &base) && session.holds_its_save(&engine) {
            return None;
        }
        let document =
            bridge.take_document(session.relative_path(), &base, session.loaded_file())?;
        // The document merges both versions, so each stays in the history.
        if let Some((mine, file)) = session.versions()
            && let Err(error) = engine.keep_raw_versions(session.relative_path(), &mine, &file)
        {
            tracing::warn!(code = %error.code, "the versions of a note weren't kept");
            bridge.close(document.rid);
            return None;
        }
        session.types_here(&engine);
        let effects = session.step(SaveEvent::DocumentArrived(document.rid), Instant::now());
        if has(&effects, |effect| {
            matches!(effect, SaveEffect::CloseDocument(_))
        }) {
            bridge.close(document.rid);
            return None;
        }
        Some(document.catch_up(&base, shown))
    }

    /// Whether the note in `tab` just stopped living in its document, so
    /// the editor leaves text mode. What the file holds reaches the editor
    /// as an outside edit, and text past what the document merged saves as
    /// an ordinary edit. `last` gives the editor's version and text once it
    /// has taken the document's last changes, which a tab in the background
    /// hasn't: without them its old text would count as your edit.
    pub fn take_note_left(&mut self, tab: TabId, last: impl FnOnce() -> (usize, String)) -> bool {
        let Some(bridge) = self.text_bridge() else {
            return false;
        };
        let Some(session) = self.notes.sessions.get_mut(&tab) else {
            return false;
        };
        let Some(left) = session.text_mode().and_then(|rid| bridge.take_left(&rid)) else {
            return false;
        };
        let (version, text) = last();
        session.step(
            SaveEvent::Edited {
                version,
                text: &text,
            },
            Instant::now(),
        );
        let rejoin = left.why == crate::sync::workspace::text::LeftWhy::Moved;
        session.step(
            SaveEvent::LeftTextMode {
                merged: &left.body,
                rejoin,
            },
            Instant::now(),
        );
        self.check_note_files(&[tab]);
        self.listeners.emit(Change::Note);
        true
    }

    /// Tells the sync client where your cursors are in the note in `tab`.
    pub fn set_note_selections(
        &self,
        tab: TabId,
        ranges: Vec<crate::sync::workspace::presence::SelectionRange>,
        typing: bool,
    ) {
        if let (Some(bridge), Some(rid)) = (
            self.text_bridge(),
            self.notes.sessions.get(&tab).and_then(|s| s.text_mode()),
        ) {
            bridge.set_selections(rid, ranges, typing);
        }
    }

    /// The collaborators' cursors in the note in `tab`.
    pub fn note_cursors(&self, tab: TabId) -> Vec<crate::sync::workspace::presence::Cursor> {
        match (
            self.text_bridge(),
            self.notes.sessions.get(&tab).and_then(|s| s.text_mode()),
        ) {
            (Some(bridge), Some(rid)) => bridge.cursors(&rid),
            _ => Vec::new(),
        }
    }

    /// Start the saves due at `now`. Clients call this every frame, and
    /// again at [`App::next_note_save`].
    pub fn save_due_notes(&mut self, now: Instant) {
        if self.workspace.is_none() {
            return;
        }
        let bridge = self.text_bridge();
        let ticks: Vec<(TabId, bool)> = self
            .notes
            .sessions
            .iter()
            .map(|(tab, session)| (*tab, awaits_document(bridge.as_deref(), session)))
            .collect();
        for (tab, awaiting) in ticks {
            if let Some(session) = self.notes.sessions.get_mut(&tab) {
                let effects = session.step(SaveEvent::Tick { awaiting }, now);
                self.run_note_effects(tab, effects);
            }
        }
    }

    /// When typing makes the next save due.
    pub fn next_note_save(&self) -> Option<Instant> {
        let bridge = self.text_bridge();
        self.notes
            .sessions
            .values()
            .filter_map(|session| session.next_due(awaits_document(bridge.as_deref(), session)))
            .min()
    }

    /// Save the note in the tab `tab` now, as Mod-S and Try again do.
    pub fn save_note_now(&mut self, tab: TabId) {
        if let Some(session) = self.notes.sessions.get_mut(&tab) {
            session.step(SaveEvent::SaveSoon, Instant::now());
            self.start_note_write(tab);
            self.listeners.emit(Change::Note);
        }
    }

    /// Start saving the note the window shows, when it has unsaved edits,
    /// as you switch to another tab.
    pub(super) fn save_leaving_note(&mut self) {
        let Some(tab) = self.tabs.active().map(crate::Tab::id) else {
            return;
        };
        if self
            .notes
            .sessions
            .get(&tab)
            .is_some_and(|session| session.is_unsaved() && !session.is_saving())
        {
            self.save_note_now(tab);
        }
    }

    /// Save the note the window shows now.
    pub(super) fn save_active_note(&mut self) {
        if let Some(tab) = self.tabs.active().map(crate::Tab::id) {
            self.save_note_now(tab);
        }
    }

    /// What the editor in the tab `tab` has to catch up on after a save.
    pub fn take_note_sync(&mut self, tab: TabId) -> Option<NoteSync> {
        self.notes.sessions.get_mut(&tab)?.take_sync()
    }

    /// The text the editor in the tab `tab` shows in place of its own,
    /// after Discard changes dropped the edits that weren't on disk.
    pub fn take_note_reset(&mut self, tab: TabId) -> Option<String> {
        self.notes.sessions.get_mut(&tab)?.take_reset()
    }

    /// Select and scroll to `range` in the note open in `tab`, as a link
    /// to one of its own headings does. `range` is bytes of the file's
    /// whole text with LF line breaks and no byte-order mark, frontmatter
    /// included, as Noura reads the file. The editor shows it once it
    /// holds the note's text, through [`Self::take_note_reveal`]; a later
    /// reveal replaces one still waiting, and closing the tab drops it.
    pub fn reveal_in_note(&mut self, tab: TabId, range: Range<usize>) {
        let open = self
            .tabs
            .get(tab)
            .or_else(|| self.side_tabs.get(tab))
            .and_then(crate::Tab::file)
            .is_some_and(|file| opens_in_editor(&file.relative_path));
        if open {
            self.notes.reveals.insert(tab, range);
            self.listeners.emit(Change::Note);
        }
    }

    /// The range the editor of the note in `tab` selects and scrolls to
    /// now, as bytes of the editor's text, once: what
    /// [`Self::reveal_in_note`] or [`Self::open_file_at`] asked for. A
    /// managed note's editor shows the text after its frontmatter, so a
    /// range inside the frontmatter shows the start of the text, and a
    /// range past the end shows the end. `None` until the note is read.
    pub fn take_note_reveal(&mut self, tab: TabId) -> Option<Range<usize>> {
        let session = self.notes.sessions.get(&tab)?;
        let range = self.notes.reveals.remove(&tab)?;
        Some(session.editor_range(range))
    }

    /// Wait at most `timeout` for a running save before a rename, a move
    /// or a drag out, instead of 30 seconds. Tests only.
    #[doc(hidden)]
    pub fn set_note_flush_timeout_for_testing(&mut self, timeout: Duration) {
        self.notes.flush_timeout = timeout;
    }

    /// Whether a note save is running.
    pub fn is_saving_notes(&self) -> bool {
        self.notes.sessions.values().any(NoteSession::is_saving)
    }

    /// Whether any open note has edits that aren't on disk yet.
    pub fn has_unsaved_notes(&self) -> bool {
        self.notes.sessions.values().any(NoteSession::is_unsaved)
    }

    /// Save every open note now and wait for the saves, as the app ends
    /// without asking, as when the system quits Noura at logout. Nothing
    /// can ask about a save that fails then: its edits stay off the disk.
    /// Returns whether every note is on disk.
    pub fn save_notes_before_exit(&mut self) -> bool {
        let deadline = Instant::now() + EXIT_SAVE_TIMEOUT;
        let mut typing = self.send_all_typing();
        if let Some(leaving) = &mut self.leaving {
            typing.append(&mut leaving.typing);
        }
        typing.extend(self.late.take().into_iter().flat_map(|(sent, _)| sent));
        // A note's text, then its property edits: two writes at most, and
        // a write that failed before gets one more try.
        let mut started: HashMap<TabId, u8> = HashMap::new();
        loop {
            let next: Vec<TabId> = self
                .notes
                .sessions
                .iter()
                .filter(|(tab, session)| {
                    session.is_unsaved()
                        && !session.is_saving()
                        && started.get(*tab).copied().unwrap_or(0) < 2
                })
                .map(|(tab, _)| *tab)
                .collect();
            for tab in next {
                *started.entry(tab).or_default() += 1;
                if let Some(session) = self.notes.sessions.get_mut(&tab) {
                    session.step(SaveEvent::SaveSoon, Instant::now());
                }
                self.start_note_write(tab);
            }
            if !self.is_saving_notes() {
                break;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            match self.notes.results.recv_timeout(left) {
                Ok(result) => {
                    self.finish_note_write(result);
                }
                Err(_) => {
                    tracing::warn!("a note save didn't finish before the app ended");
                    break;
                }
            }
        }
        if !typing.is_empty() {
            self.wait_for_typing(&typing);
        }
        let saved = !self.has_unsaved_notes();
        if !saved {
            tracing::warn!("the app ended with a note that couldn't save");
        }
        self.listeners.emit(Change::Note);
        saved
    }

    /// Read the Markdown file in the tab `tab` again, after it couldn't
    /// open, as the tab's Try again does.
    pub fn retry_note(&mut self, tab: TabId) {
        if self.notes.unreadable.remove(&tab).is_some() {
            self.sync_notes();
            self.listeners.emit(Change::Note);
        }
    }

    /// Read the files that couldn't open again, as when the files changed:
    /// a file that downloaded or became UTF-8 text opens in its tab.
    pub(super) fn retry_unreadable_notes(&mut self) {
        if !self.notes.unreadable.is_empty() {
            self.notes.unreadable.clear();
            self.sync_notes();
            self.listeners.emit(Change::Note);
        }
    }

    /// Read the files of the notes in `tabs` again, when they changed
    /// since Noura read them and the notes have nothing unsaved. Each
    /// editor takes its file's text.
    pub(super) fn reread_notes(&mut self, tabs: &[TabId]) {
        if self.workspace.is_none() {
            return;
        }
        let mut changed = false;
        for tab in tabs {
            if let Some(session) = self.notes.sessions.get_mut(tab) {
                let effects = session.step(SaveEvent::Reread, Instant::now());
                let effects = self.run_note_effects(*tab, effects);
                changed |= has(&effects, |effect| matches!(effect, SaveEffect::Show));
            }
        }
        if changed {
            self.listeners.emit(Change::Note);
        }
    }

    /// Bring each open note in line with its file after the files changed:
    /// a note with nothing unsaved shows what another app wrote, as an
    /// outside edit that keeps the caret where it is. A note with unsaved
    /// edits merges the other app's edit at its next save, or finds that
    /// both changed the same text. A note whose file went away offers
    /// Restore, and one whose file came back, or changed again during a
    /// conflict, saves at once.
    pub(super) fn check_notes_on_disk(&mut self) {
        let tabs: Vec<TabId> = self.notes.sessions.keys().copied().collect();
        self.check_note_files(&tabs);
    }

    /// [`Self::check_notes_on_disk`] after a new listing of the files. A
    /// note whose file the newest listing shows at the revision the note
    /// holds has nothing new on disk, so Noura doesn't read it again.
    pub(super) fn check_listed_notes(&mut self) {
        let listing = self.session.link_files.listing();
        let tabs: Vec<TabId> = self
            .notes
            .sessions
            .iter()
            .filter(|(_, session)| {
                !listing
                    .revision(session.relative_path())
                    .is_some_and(|revision| session.holds_revision(revision))
            })
            .map(|(tab, _)| *tab)
            .collect();
        self.check_note_files(&tabs);
    }

    fn check_note_files(&mut self, tabs: &[TabId]) {
        if self.workspace.is_none() {
            return;
        }
        let mut shown = false;
        let mut changed = Vec::new();
        for tab in tabs {
            let Some(session) = self.notes.sessions.get_mut(tab) else {
                continue;
            };
            let effects = session.step(SaveEvent::FilesChanged, Instant::now());
            for effect in self.run_note_effects(*tab, effects) {
                match effect {
                    SaveEffect::Show => shown = true,
                    SaveEffect::StartWrite => changed.push(*tab),
                    _ => {}
                }
            }
        }
        for tab in &changed {
            self.start_note_write(*tab);
        }
        if shown || !changed.is_empty() {
            self.listeners.emit(Change::Note);
        }
    }

    /// Open the conflict review of the note in `tab`, as the banner's
    /// Compare does.
    pub fn review_conflict(&mut self, tab: TabId) {
        if let Some(session) = self.notes.sessions.get_mut(&tab)
            && has(
                &session.step(SaveEvent::Review(true), Instant::now()),
                |effect| matches!(effect, SaveEffect::Show),
            )
        {
            self.listeners.emit(Change::Note);
        }
    }

    /// Close the conflict review of the note in `tab` and keep editing.
    /// Saves still wait, and a banner opens the review again.
    pub fn close_conflict_review(&mut self, tab: TabId) {
        if let Some(session) = self.notes.sessions.get_mut(&tab)
            && has(
                &session.step(SaveEvent::Review(false), Instant::now()),
                |effect| matches!(effect, SaveEffect::Show),
            )
        {
            self.listeners.emit(Change::Note);
        }
    }

    /// Choose which version the conflict of the note in `tab` keeps.
    /// Nothing happens until you confirm with [`App::confirm_version`].
    pub fn choose_version(&mut self, tab: TabId, choice: ConflictChoice) {
        if let Some(session) = self.notes.sessions.get_mut(&tab)
            && has(
                &session.step(SaveEvent::Choose(Some(choice)), Instant::now()),
                |effect| matches!(effect, SaveEffect::Show),
            )
        {
            self.listeners.emit(Change::Note);
        }
    }

    /// Take back the version you chose, and keep reviewing.
    pub fn cancel_version_choice(&mut self, tab: TabId) {
        if let Some(session) = self.notes.sessions.get_mut(&tab)
            && has(
                &session.step(SaveEvent::Choose(None), Instant::now()),
                |effect| matches!(effect, SaveEffect::Show),
            )
        {
            self.listeners.emit(Change::Note);
        }
    }

    /// Keep the version you chose for the conflict of the note in `tab`,
    /// once a running save attempt is in. The version it replaces goes to
    /// the workspace's history folder first.
    pub fn confirm_version(&mut self, tab: TabId) {
        if !self.wait_for_note_save(tab) || self.workspace.is_none() {
            return;
        }
        if let Some(session) = self.notes.sessions.get_mut(&tab) {
            let effects = session.step(SaveEvent::Confirm, Instant::now());
            self.run_note_effects(tab, effects);
            self.listeners.emit(Change::Note);
            self.edited_while_leaving();
        }
    }

    /// Write the note in `tab` back where its file was, after another
    /// program deleted the file while the note had unsaved edits. When a
    /// file is there again, nothing is replaced: the note's typing meets
    /// that file as another app's edit would.
    pub fn restore_note(&mut self, tab: TabId) {
        if !self.wait_for_note_save(tab) || self.workspace.is_none() {
            return;
        }
        let Some(session) = self.notes.sessions.get_mut(&tab) else {
            return;
        };
        // Only a note whose file went away restores.
        let effects = session.step(SaveEvent::Restore, Instant::now());
        if effects.is_empty() {
            return;
        }
        let path = session.relative_path().to_owned();
        for effect in self.run_note_effects(tab, effects) {
            match effect {
                SaveEffect::Restored => self
                    .show_change(&[crate::files::TreeEdit::Added(&path, crate::EntryKind::File)]),
                SaveEffect::CheckFile => self.check_note_files(&[tab]),
                _ => {}
            }
        }
        self.listeners.emit(Change::Note);
        self.edited_while_leaving();
    }

    /// Wait at most the flush timeout for a running save of the note in
    /// `tab`. Returns whether none runs now.
    fn wait_for_note_save(&mut self, tab: TabId) -> bool {
        let deadline = Instant::now() + self.notes.flush_timeout;
        while self
            .notes
            .sessions
            .get(&tab)
            .is_some_and(NoteSession::is_saving)
        {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.notes.results.recv_timeout(left) {
                Ok(result) => {
                    self.finish_note_write(result);
                }
                Err(_) => return false,
            }
        }
        true
    }

    /// The tabs whose note has edits that aren't on disk yet.
    pub(super) fn unsaved_note_tabs(&self) -> Vec<TabId> {
        self.notes
            .sessions
            .iter()
            .filter(|(_, session)| session.is_unsaved())
            .map(|(tab, _)| *tab)
            .collect()
    }

    /// Rename the note in the tab `tab` from its name field to `typed`. The
    /// name loses what a file name can't hold; an empty or unchanged name
    /// keeps the old one, and so does a taken one, which the note's
    /// [`NoteSession::name_problem`] then explains. The note keeps its ID,
    /// and a plain-text or code file keeps its extension.
    pub fn rename_note(&mut self, tab: TabId, typed: &str) {
        let Some(session) = self.notes.sessions.get_mut(&tab) else {
            return;
        };
        session.set_name_problem(None);
        let name = local_core::normalize_file_name(typed);
        let from = session.relative_path().to_owned();
        if name.is_empty() || name == session.name() {
            self.listeners.emit(Change::Note);
            return;
        }
        let name = session.renamed_file_name(&name);
        if let Err((_, problem)) = self.flush_notes_inside(&from) {
            self.set_name_problem(
                tab,
                format!("Noura couldn't save the note first. {}", problem.reason),
            );
            return;
        }
        let Some(workspace) = &self.workspace else {
            return;
        };
        match workspace.rename(&from, &name) {
            Ok(to) => {
                self.dismiss_notice();
                self.follow_move(&from, &to);
            }
            Err(error) => {
                let problem = if error.code == "name_taken" {
                    "A file with that name already exists in this folder.".to_owned()
                } else {
                    error.message
                };
                let to = crate::operations::renamed_path(&from, &name, false);
                self.follow_failed_change(&from, Some(&to));
                self.set_name_problem(tab, problem);
            }
        }
        self.listeners.emit(Change::Note);
    }

    fn set_name_problem(&mut self, tab: TabId, problem: String) {
        if let Some(session) = self.notes.sessions.get_mut(&tab) {
            session.set_name_problem(Some(problem));
        }
        self.listeners.emit(Change::Note);
    }

    /// The prompt about a note that couldn't save before something closed.
    pub fn unsaved_prompt(&self) -> Option<&UnsavedPrompt> {
        self.leaving
            .as_ref()?
            .prompt
            .as_ref()
            .map(|(_, prompt)| prompt)
    }

    /// Whether something waits for notes to save before it happens: a tab
    /// or this window closing, or a quit or a switch to another workspace
    /// that any window asked for. A client keeps polling the window
    /// meanwhile, even while it draws no frame, as when it is minimized.
    pub fn is_leaving(&self) -> bool {
        self.leaving.is_some() || self.late.is_some() || self.session.departure().is_some()
    }

    /// Try the failed saves again, and close once they succeed.
    pub fn retry_leaving(&mut self) {
        let Some(leaving) = &mut self.leaving else {
            return;
        };
        leaving.prompt = None;
        let action = leaving.action.clone();
        for tab in self.leaving_tabs(&action) {
            if let Some(session) = self.notes.sessions.get_mut(&tab)
                && session.is_unsaved()
            {
                session.step(SaveEvent::SaveSoon, Instant::now());
                self.start_note_write(tab);
            }
        }
        self.listeners.emit(Change::Note);
        self.advance_leaving();
    }

    /// Close nothing and show the note that couldn't save. A quit or a
    /// workspace switch stops in every window.
    pub fn keep_editing(&mut self) {
        let Some(leaving) = self.leaving.take() else {
            return;
        };
        if let Leave::Depart { round, .. } = leaving.action {
            self.session.end_departure(self.key, round);
        }
        if let Some((tab, _)) = leaving.prompt {
            self.activate_tab(tab);
        }
        self.listeners.emit(Change::Note);
    }

    /// Drop the edits of the note the prompt names, leaving its file as it
    /// is on disk, and close once the other notes are saved.
    pub fn discard_and_leave(&mut self) {
        let Some((tab, _)) = self
            .leaving
            .as_mut()
            .and_then(|leaving| leaving.prompt.take())
        else {
            return;
        };
        if let Some(session) = self.notes.sessions.get_mut(&tab) {
            session.step(SaveEvent::Discard, Instant::now());
        }
        self.listeners.emit(Change::Note);
        self.advance_leaving();
    }

    /// Do `action` once the notes it closes are on disk. Their saves start
    /// now; a failed one shows [`App::unsaved_prompt`]. While another leave
    /// waits, `action` joins it: another tab's close adds that tab, and
    /// closing the window, quitting or switching workspace takes its place.
    pub(super) fn leave(&mut self, action: Leave) {
        let (action, before) = match &self.leaving {
            None => (action, Vec::new()),
            Some(leaving) => match widen(&leaving.action, action) {
                Some(action) => (action, self.leaving_tabs(&leaving.action)),
                None => return,
            },
        };
        for tab in self.leaving_tabs(&action) {
            if before.contains(&tab) {
                continue;
            }
            if let Some(session) = self.notes.sessions.get_mut(&tab)
                && session.is_unsaved()
            {
                session.step(SaveEvent::SaveSoon, Instant::now());
                self.start_note_write(tab);
            }
        }
        match &mut self.leaving {
            Some(leaving) => {
                leaving.action = action;
            }
            None => {
                self.leaving = Some(Leaving {
                    action,
                    prompt: None,
                    typing: Vec::new(),
                    typing_until: None,
                });
            }
        }
        self.listeners.emit(Change::Note);
        self.advance_leaving();
    }

    /// Whether the window waits to close, or to quit or switch workspace
    /// with the others.
    pub(super) fn is_leaving_window(&self) -> bool {
        self.leaving.as_ref().is_some_and(|leaving| {
            matches!(leaving.action, Leave::CloseWindow | Leave::Depart { .. })
        })
    }

    /// Go on with a leave once the plugins saved what it sent them, or once
    /// it waited for them long enough.
    pub(super) fn typing_sent_while_leaving(&mut self) {
        let Some(leaving) = &self.leaving else {
            return;
        };
        if leaving.typing.is_empty() {
            return;
        }
        let answered = self.plugins_answered(&leaving.typing);
        if !answered {
            let late = |until| Instant::now() >= until;
            if !leaving.typing_until.is_none_or(late) {
                return;
            }
        }
        if let Some(leaving) = &mut self.leaving {
            let sent = std::mem::take(&mut leaving.typing);
            #[cfg(feature = "test-hooks")]
            if let Some(until) = leaving.typing_until {
                let left = until.saturating_duration_since(Instant::now());
                let over = Instant::now().saturating_duration_since(until);
                self.typing_waits
                    .push((TYPING_TIMEOUT + over).saturating_sub(left));
            }
            if !answered && !self.stayed {
                self.keep_editing();
                self.show_not_taken(&sent);
                return;
            }
        }
        self.advance_leaving();
        self.note_text_held();
    }

    /// Hand what you still type in plugins' fields to the plugins before the
    /// window goes. Returns whether the leave waits for them.
    fn typing_holds_leave(&mut self) -> bool {
        if !self.is_leaving_window() {
            return false;
        }
        // Sending takes answers, which must not end the leave meanwhile.
        let late = self.late.take();
        let waiting = self.leaving.as_mut().map(|leaving| {
            if let Some((_, until)) = &late {
                leaving.typing_until = Some(*until);
            }
            std::mem::take(&mut leaving.typing)
        });
        let mut asked = waiting.unwrap_or_default();
        asked.extend(late.into_iter().flat_map(|(sent, _)| sent));
        asked.extend(self.send_all_typing());
        asked.retain(|asked| !self.plugins_answered(std::slice::from_ref(asked)));
        // It stays only once.
        let stayed = self.stayed;
        let limit = if stayed {
            AGAIN_TIMEOUT
        } else {
            TYPING_TIMEOUT
        };
        let Some(leaving) = &mut self.leaving else {
            return false;
        };
        if asked.is_empty() {
            return false;
        }
        let now = Instant::now();
        if now >= *leaving.typing_until.get_or_insert(now + limit) {
            if !stayed {
                self.keep_editing();
                self.show_not_taken(&asked);
            }
            return false;
        }
        leaving.typing = asked;
        self.note_text_held();
        true
    }

    /// Ask every window to save its notes, and then quit, open another
    /// workspace or restart to update as `then` says. A tab or this window that waits to close
    /// gives way to it. Nothing happens while this window already takes
    /// part in a departure, or while another window's departure waits.
    pub(super) fn depart(&mut self, then: Departure) {
        if matches!(
            &self.leaving,
            Some(Leaving {
                action: Leave::Depart { .. },
                ..
            })
        ) {
            return;
        }
        let Some(round) = self.session.begin_departure(self.key) else {
            return;
        };
        self.departure_seen = round;
        self.leave(Leave::Depart {
            round,
            then: Some(then),
        });
    }

    /// Take part in another window's quit or workspace switch, and go
    /// ahead with this window's own once every window is ready. Returns
    /// whether anything changed.
    pub(super) fn poll_departure(&mut self) -> bool {
        let current = self.session.departure();
        // Windows that wait for the client to show them take part too.
        if current.is_some() {
            for window in &mut self.opened_windows {
                window.poll();
            }
        }
        if let Some(Leaving {
            action: Leave::Depart { round, then },
            prompt,
            ..
        }) = &self.leaving
        {
            let (round, then, asking) = (*round, then.clone(), prompt.is_some());
            if current.map(|(current, _)| current) != Some(round) {
                // It went ahead, or a window kept editing.
                if let Some(leaving) = self.leaving.take()
                    && let Some(until) = leaving.typing_until
                    && !leaving.typing.is_empty()
                {
                    self.stayed = false;
                    self.late = Some((leaving.typing, until));
                }
                self.listeners.emit(Change::Note);
                return true;
            }
            if let Some(then) = then
                && !asking
                && self.session.all_ready(round)
            {
                self.go_ahead(round, then);
                return true;
            }
            return false;
        }
        let Some((round, by)) = current else {
            return false;
        };
        if by == self.key || round <= self.departure_seen {
            return false;
        }
        self.departure_seen = round;
        let action = Leave::Depart { round, then: None };
        match &mut self.leaving {
            // Closing a tab or this window waits too; the departure closes
            // them anyway.
            Some(leaving) => {
                leaving.action = action;
                self.advance_leaving();
            }
            None => self.leave(action),
        }
        true
    }

    /// The tabs whose notes `action` waits for.
    fn leaving_tabs(&self, action: &Leave) -> Vec<TabId> {
        match action {
            Leave::CloseTabs(tabs) => tabs.clone(),
            Leave::CloseWindow | Leave::Depart { .. } => {
                self.notes.sessions.keys().copied().collect()
            }
        }
    }

    /// Close once every note the leave waits for is on disk, or ask once a
    /// save failed and no save runs. A departure waits on until every
    /// window is ready, and an edit made meanwhile saves first.
    fn advance_leaving(&mut self) {
        let Some(leaving) = &self.leaving else {
            return;
        };
        if leaving.prompt.is_some() {
            return;
        }
        let action = leaving.action.clone();
        if self.typing_holds_leave() {
            if let Leave::Depart { round, .. } = action {
                self.session.set_ready(self.key, round, false);
            }
            return;
        }
        if self.leaving.is_none() {
            // Text that wasn't saved keeps the window open.
            return;
        }
        let mut failed: Option<(TabId, String, SaveProblem)> = None;
        let mut waiting = Vec::new();
        for tab in self.leaving_tabs(&action) {
            let Some(session) = self.notes.sessions.get(&tab) else {
                continue;
            };
            if !session.is_unsaved() {
                continue;
            }
            match session.save_problem() {
                _ if session.is_saving() => waiting.push(tab),
                Some(problem) => {
                    failed.get_or_insert((tab, session.name(), problem.clone()));
                }
                None => waiting.push(tab),
            }
        }
        if let Leave::Depart { round, .. } = action
            && (failed.is_some() || !waiting.is_empty())
        {
            self.session.set_ready(self.key, round, false);
        }
        if !waiting.is_empty() {
            for tab in waiting {
                if let Some(session) = self.notes.sessions.get_mut(&tab)
                    && !session.is_saving()
                {
                    session.step(SaveEvent::SaveSoon, Instant::now());
                }
                self.start_note_write(tab);
            }
            return;
        }
        if let Some((tab, name, problem)) = failed {
            let lang = self.lang();
            if let Some(leaving) = &mut self.leaving {
                let title = format!("Couldn\u{2019}t save \u{201c}{name}\u{201d}");
                let message = format!("{} Your changes are still in the note.", problem.reason);
                leaving.prompt = Some((
                    tab,
                    UnsavedPrompt {
                        title: lang.message(&title).into_owned(),
                        message: lang.message(&message).into_owned(),
                    },
                ));
            }
            self.listeners.emit(Change::Note);
            return;
        }
        match action {
            Leave::Depart { round, then } => {
                let all = self.session.set_ready(self.key, round, true);
                if all && let Some(then) = then {
                    self.go_ahead(round, then);
                }
            }
            action => {
                self.leaving = None;
                self.carry_out(action);
            }
        }
    }

    /// An edit while something waits for the notes to save: it saves
    /// before anything closes.
    fn edited_while_leaving(&mut self) {
        if self.leaving.is_some() {
            self.advance_leaving();
        }
    }

    fn carry_out(&mut self, action: Leave) {
        match action {
            Leave::CloseTabs(tabs) => {
                for tab in tabs {
                    self.close_tab_now(tab);
                }
            }
            Leave::CloseWindow => self.close_window_now(),
            Leave::Depart { .. } => {}
        }
    }

    /// Every window's notes are on disk: quit, open the workspace, or
    /// install the update and restart.
    fn go_ahead(&mut self, round: u64, then: Departure) {
        self.leaving = None;
        self.session.end_departure(self.key, round);
        self.listeners.emit(Change::Note);
        match then {
            Departure::Quit => {
                self.quit = true;
                self.listeners.emit(Change::Window);
            }
            Departure::Open(job) => self.start(job),
            Departure::Restart => self.updates.restart(),
        }
    }

    /// Hand the next write of the note in `tab` to a worker thread.
    fn start_note_write(&mut self, tab: TabId) {
        if self.workspace.is_none() {
            return;
        }
        if let Some(session) = self.notes.sessions.get_mut(&tab) {
            let effects = session.step(SaveEvent::StartWrite, Instant::now());
            self.run_note_effects(tab, effects);
        }
    }

    /// Carry out the effects of a step of the note in `tab` that reach the
    /// workspace: hand a write to a worker thread, and read, restore or
    /// resolve the note's file, stepping the note with what each found.
    /// Returns the effects left for the caller, which decides what they
    /// mean where it stands.
    fn run_note_effects(&mut self, tab: TabId, effects: Vec<SaveEffect>) -> Vec<SaveEffect> {
        let Some(engine) = self
            .workspace
            .as_deref()
            .map(crate::Workspace::shared_engine)
        else {
            return effects;
        };
        let mut effects = VecDeque::from(effects);
        let mut left = Vec::new();
        let typed_in = |app: &Self| {
            let session = app.notes.sessions.get(&tab);
            session.and_then(|session| session.typed_in().cloned())
        };
        while let Some(effect) = effects.pop_front() {
            let event = match effect {
                SaveEffect::Write(write) => {
                    self.spawn_note_write(tab, write, &engine);
                    continue;
                }
                SaveEffect::Read(why) => {
                    let Some(session) = self.notes.sessions.get(&tab) else {
                        break;
                    };
                    SaveEvent::Read(why, engine.read_raw_markdown(session.relative_path()))
                }
                SaveEffect::Restore(input) => {
                    let path = input.relative_path.clone();
                    let write = || engine.restore_raw_markdown(input);
                    let typed_in = typed_in(self);
                    let restored = write_typed(&engine, &path, typed_in.as_ref(), write, |_| true);
                    SaveEvent::Restored(restored)
                }
                SaveEffect::Resolve(choice, input) => {
                    let path = input.relative_path.clone();
                    let write = || engine.resolve_raw_conflict(input);
                    let typed_in = typed_in(self).filter(|_| choice == ConflictChoice::Mine);
                    let resolved = write_typed(&engine, &path, typed_in.as_ref(), write, |_| true);
                    SaveEvent::Resolved(choice, resolved)
                }
                SaveEffect::CloseDocument(rid) => {
                    if let Some(bridge) = self.text_bridge() {
                        bridge.close(rid);
                    }
                    continue;
                }
                effect => {
                    left.push(effect);
                    continue;
                }
            };
            let Some(session) = self.notes.sessions.get_mut(&tab) else {
                break;
            };
            effects.extend(session.step(event, Instant::now()));
        }
        left
    }

    /// Run `write` for the note in `tab` on a worker thread.
    fn spawn_note_write(
        &mut self,
        tab: TabId,
        write: Write,
        engine: &std::sync::Arc<local_core::WorkspaceEngine>,
    ) {
        let listeners = self.listeners.clone();
        let spawned = self.notes.spawn(tab, write, engine.clone(), move || {
            listeners.emit(Change::WorkFinished);
        });
        if let Some(write) = spawned {
            // No thread to run it on: write here instead.
            let written = write.run(engine);
            self.finish_note_write(Finished { tab, written });
        }
    }

    /// Take a finished write. Returns whether the files changed while it
    /// ran, so the note's file needs another look.
    fn finish_note_write(&mut self, finished: Finished) -> bool {
        let bridge = self.text_bridge();
        let postponed = matches!(
            finished.written,
            crate::notes::Written::Text(Ok(local_core::RawSaveResult::Conflict { .. }))
        ) && self
            .notes
            .sessions
            .get(&finished.tab)
            .is_some_and(|session| awaits_document(bridge.as_deref(), session));
        if let (Some(bridge), Some(session)) =
            (self.text_bridge(), self.notes.sessions.get(&finished.tab))
        {
            bridge.ask_again(session.relative_path());
        }
        let Some(session) = self.notes.sessions.get_mut(&finished.tab) else {
            return false;
        };
        let event = if postponed {
            SaveEvent::Postponed
        } else {
            SaveEvent::Written(finished.written)
        };
        let effects = session.step(event, Instant::now());
        let mut look_again = false;
        for effect in effects {
            match effect {
                SaveEffect::Merged => self.merged_notice(finished.tab),
                SaveEffect::LookAgain => look_again = true,
                _ => {}
            }
        }
        look_again
    }

    /// Say that a save merged another app's edit with your typing.
    fn merged_notice(&mut self, tab: TabId) {
        let name = self
            .notes
            .sessions
            .get(&tab)
            .map(NoteSession::name)
            .unwrap_or_default();
        self.show_done(
            "Merged changes from another app",
            format!("Kept your typing in \u{201c}{name}\u{201d} and the other app\u{2019}s edits."),
            false,
        );
    }

    /// Take the results of the saves that finished. Returns whether any
    /// did.
    pub(super) fn collect_note_writes(&mut self) -> bool {
        let mut finished = Vec::new();
        while let Ok(result) = self.notes.results.try_recv() {
            finished.push(result);
        }
        if finished.is_empty() {
            return false;
        }
        let mut look_again = Vec::new();
        for result in finished {
            let tab = result.tab;
            if self.finish_note_write(result) {
                look_again.push(tab);
            }
        }
        self.check_note_files(&look_again);
        self.listeners.emit(Change::Note);
        self.advance_leaving();
        true
    }

    /// Save every note at `relative_path`, or inside the folder there, and
    /// return once the saves are on disk, as before the file moves or goes
    /// to another app. Fails with the note's name and the reason when a
    /// save fails.
    pub(super) fn flush_notes_inside(
        &mut self,
        relative_path: &str,
    ) -> Result<(), (String, SaveProblem)> {
        let tabs: Vec<TabId> = self
            .notes
            .sessions
            .iter()
            .filter(|(_, session)| {
                remap(session.relative_path(), relative_path, relative_path).is_some()
            })
            .map(|(tab, _)| *tab)
            .collect();
        let Some(engine) = self
            .workspace
            .as_deref()
            .map(crate::Workspace::shared_engine)
        else {
            return Ok(());
        };
        for tab in tabs {
            // A running save finishes first.
            if !self.wait_for_note_save(tab) {
                // It may still land later, so nothing moves meanwhile.
                let name = self
                    .notes
                    .sessions
                    .get(&tab)
                    .map(NoteSession::name)
                    .unwrap_or_default();
                let problem = SaveProblem {
                    reason: "It's still saving. Try again in a moment.".to_owned(),
                };
                return Err((name, problem));
            }
            // The text, then any property edits.
            let mut merged = false;
            for _ in 0..2 {
                let Some(session) = self.notes.sessions.get_mut(&tab) else {
                    break;
                };
                let write = session
                    .step(SaveEvent::StartWrite, Instant::now())
                    .into_iter()
                    .find_map(|effect| match effect {
                        SaveEffect::Write(write) => Some(write),
                        _ => None,
                    });
                let Some(write) = write else {
                    break;
                };
                let written = write.run(&engine);
                let effects = session.step(SaveEvent::Written(written), Instant::now());
                merged |= has(&effects, |effect| matches!(effect, SaveEffect::Merged));
            }
            if merged {
                self.merged_notice(tab);
            }
            if let Some(session) = self.notes.sessions.get(&tab)
                && session.is_unsaved()
                && let Some(problem) = session.save_problem()
            {
                return Err((session.name(), problem.clone()));
            }
        }
        self.listeners.emit(Change::Note);
        Ok(())
    }

    /// Save the notes at `relative_path`, or inside the folder there, before
    /// `doing` something to the item there. Returns whether they're on
    /// disk; a notice says why when one isn't.
    pub(super) fn save_before(&mut self, relative_path: &str, doing: &str) -> bool {
        match self.flush_notes_inside(relative_path) {
            Ok(()) => true,
            Err((name, problem)) => {
                let title = format!("Couldn\u{2019}t save \u{201c}{name}\u{201d} before {doing}");
                self.show_notice(&title, AppError::new("save_failed", problem.reason), None);
                false
            }
        }
    }

    /// Bring the note sessions in line with the tabs: open each Markdown,
    /// plain-text or code file a tab shows, follow tabs whose file moved,
    /// and drop the sessions of closed tabs.
    pub(super) fn sync_notes(&mut self) {
        self.open_notes();
        self.note_text_held();
    }

    /// Tell the other windows whether a quit or a workspace switch has to
    /// wait for this one.
    pub(super) fn note_text_held(&self) {
        let waits = |leaving: &Leaving| !leaving.typing.is_empty();
        let has_text = !self.notes.sessions.is_empty()
            || self.holds_typing()
            || self.late.is_some()
            || self.leaving.as_ref().is_some_and(waits);
        self.session.set_has_text(self.key, has_text);
    }

    fn open_notes(&mut self) {
        let bridge = self.text_bridge();
        let forget = |path: &str| {
            if let Some(bridge) = &bridge {
                bridge.forget(path);
            }
        };
        let Some(workspace) = &self.workspace else {
            for session in self.notes.sessions.values() {
                forget(session.relative_path());
            }
            self.session.ai.typed_note_closed(self.key, None);
            self.notes.sessions.clear();
            self.notes.unreadable.clear();
            self.notes.reveals.clear();
            return;
        };
        let files: Vec<(TabId, String)> = self
            .tabs
            .list()
            .iter()
            .chain(self.side_tabs.list().iter())
            .filter_map(|tab| Some((tab.id(), tab.file()?.relative_path.clone())))
            .filter(|(_, path)| opens_in_editor(path))
            .collect();
        let open = |tab: &TabId| files.iter().any(|(id, _)| id == tab);
        self.notes.sessions.retain(|tab, session| {
            let keep = open(tab);
            let path = session.relative_path();
            if !keep && !files.iter().any(|(_, shown)| shown == path) {
                forget(path);
                self.session.ai.typed_note_closed(self.key, Some(path));
            }
            // The tab lost its file, so its document has no editor left.
            if !keep && let (Some(bridge), Some(rid)) = (&bridge, session.text_mode()) {
                bridge.close(rid);
            }
            keep
        });
        self.notes.unreadable.retain(|tab, _| open(tab));
        self.notes.reveals.retain(|tab, _| open(tab));
        for (tab, path) in &files {
            if let Some(session) = self.notes.sessions.get_mut(tab) {
                if session.relative_path() != path {
                    forget(session.relative_path());
                    self.session
                        .ai
                        .typed_note_moved(self.key, session.relative_path(), path);
                    session.step(SaveEvent::Moved(path), Instant::now());
                }
                continue;
            }
            if self.notes.unreadable.contains_key(tab) {
                continue;
            }
            match NoteSession::open(workspace.engine(), path) {
                Ok(session) => {
                    self.notes.sessions.insert(*tab, session);
                }
                Err(error) => {
                    self.notes.unreadable.insert(*tab, error);
                }
            }
        }
    }
}

/// What waits once `action` joins the leave `pending`, or `None` when
/// `pending` already covers it: closing the window or a departure closes
/// every tab, and a departure takes the place of anything else.
fn widen(pending: &Leave, action: Leave) -> Option<Leave> {
    match (pending, action) {
        (Leave::Depart { .. }, _)
        | (Leave::CloseWindow, Leave::CloseTabs(_) | Leave::CloseWindow) => None,
        (Leave::CloseTabs(tabs), Leave::CloseTabs(more)) => {
            let mut tabs = tabs.clone();
            let before = tabs.len();
            for tab in more {
                if !tabs.contains(&tab) {
                    tabs.push(tab);
                }
            }
            (tabs.len() > before).then_some(Leave::CloseTabs(tabs))
        }
        (_, action) => Some(action),
    }
}

/// Whether the window asked for the document of `session`'s note and the
/// sync thread hasn't answered yet.
fn awaits_document(bridge: Option<&crate::text_bridge::TextBridge>, session: &NoteSession) -> bool {
    bridge.is_some_and(|bridge| bridge.answering(session.relative_path()))
}

/// Whether `effects` holds one that `wanted` picks.
fn has(effects: &[SaveEffect], wanted: impl Fn(&SaveEffect) -> bool) -> bool {
    effects.iter().any(wanted)
}

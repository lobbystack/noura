//! A note's save as phases, the events that move it and the effects the app
//! carries out for it.
//!
//! [`NoteSession::step`] is the module's whole interface for change: the
//! app hands it a [`SaveEvent`] and runs the [`SaveEffect`]s it returns.
//! The session does no I/O. A write, a read of the file, a restore and a
//! conflict's resolution go out as effects, and what each one found comes
//! back as another event, so the implementation can be driven without a
//! workspace, a thread or a clock.
//!
//! The save's state has three parts, each of which changes without the
//! others:
//!
//! - [`SavePhase`]: what the file holds against the note. Ready, a
//!   conflict, or gone.
//! - The write running now, which a phase outlives: a conflict's review
//!   stays open and a gone file still offers Restore while Try again
//!   writes.
//! - [`NextSave`]: when the next save may start. On the schedule, at once,
//!   or after the next edit once a text write failed.

use std::{collections::BTreeMap, time::Instant};

use local_core::{
    ConflictResolution, CoreError, ObjectPatch, RawConflictResolveInput, RawConflictResolveResult,
    RawMarkdownRead, RawRestoreInput, RawSaveInput, RawSaveResult,
};

use super::{
    CONFLICT_REASON, ConflictChoice, GONE_REASON, NoteConflict, NoteSession, NoteSync,
    PropertyEdit, SAVE_AT_LEAST_EVERY, SAVE_PAUSE, SaveProblem, Write, Written, in_whole_file,
    is_gone, save_reason,
};

/// What the file holds against the note.
#[derive(Debug, Clone, Default)]
pub(crate) enum SavePhase {
    /// The file is where the note expects it. A save takes the file as it
    /// finds it: it merges another app's edit, or finds a conflict.
    #[default]
    Ready,
    /// Another app changed the text you typed in, in the same place.
    /// Autosave waits for your choice. Try again still writes, in case the
    /// file changed back.
    Conflict(NoteConflict),
    /// Another program deleted the file, or moved it where Noura can't
    /// follow, while the note had unsaved edits. Autosave waits for Restore
    /// or for the file to come back.
    Gone(Gone),
}

/// A note whose file went away.
#[derive(Debug, Clone, Default)]
pub(crate) struct Gone {
    /// Why Restore didn't write the file back, until the next try.
    restore_problem: Option<String>,
    /// A conflict a Try again met in a file that came back before Noura
    /// noticed it had. The note keeps it once it learns the file is back.
    conflict: Option<NoteConflict>,
}

/// A write running for a note: the editor's text and its buffer version,
/// which the file holds once the write is in.
#[derive(Debug, Clone)]
struct Writing {
    version: usize,
    sent: String,
}

/// When the next save may start, beside the phase.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum NextSave {
    /// Once typing pauses for [`SAVE_PAUSE`], or [`SAVE_AT_LEAST_EVERY`]
    /// after the oldest unsaved edit.
    #[default]
    OnSchedule,
    /// At once, as Mod-S, Try again and leaving the note ask.
    AtOnce,
    /// After the next edit or Try again, since a text write failed.
    /// `at_once` is a Try again pressed while that write ran: the save the
    /// next edit allows starts at once.
    AfterEdit { at_once: bool },
}

impl NextSave {
    /// Whether the next save starts at once once nothing holds it.
    fn at_once(self) -> bool {
        matches!(self, Self::AtOnce | Self::AfterEdit { at_once: true })
    }

    /// The next edit, a property edit included, lets saves run again.
    fn after_edit(self) -> Self {
        match self {
            Self::AfterEdit { at_once: true } => Self::AtOnce,
            Self::AfterEdit { at_once: false } => Self::OnSchedule,
            next => next,
        }
    }

    /// A write started: it answers a request for a save at once. A write
    /// that failed before still waits for an edit.
    fn started(self) -> Self {
        match self {
            Self::AtOnce => Self::OnSchedule,
            Self::AfterEdit { .. } => Self::AfterEdit { at_once: false },
            Self::OnSchedule => Self::OnSchedule,
        }
    }

    /// A text write failed: saves wait for the next edit or Try again.
    fn failed(self) -> Self {
        Self::AfterEdit {
            at_once: self.at_once(),
        }
    }
}

/// A note's save. Only [`NoteSession::step`] changes it: its fields are
/// private to this module, and each method here that changes it runs
/// under `step`.
#[derive(Debug, Clone, Default)]
pub(crate) struct Save {
    phase: SavePhase,
    /// The write running now.
    writing: Option<Writing>,
    next: NextSave,
    /// Property edits waiting to be written, in order.
    property_edits: Vec<PropertyEdit>,
    /// After a property write failed, property writes wait for the next
    /// edit or Try again. Text typed meanwhile saves on its own schedule.
    properties_held: bool,
    /// When the oldest edit not yet handed to a write happened, and the
    /// latest one.
    first_unsaved: Option<Instant>,
    last_edit: Option<Instant>,
    /// The files changed while a write ran: look at the file again once
    /// that write is in. It stays until the file is looked at, so a write
    /// that a rename or Restore waited for leaves it to the next write the
    /// app collects.
    look_again: bool,
    /// Why the last save failed, until a save succeeds.
    problem: Option<SaveProblem>,
}

impl Save {
    /// The value of the latest property edit of `key` waiting to be
    /// written.
    pub(super) fn waiting_value(&self, key: &str) -> Option<&serde_json::Value> {
        self.property_edits
            .iter()
            .rev()
            .find(|edit| edit.key == key)
            .map(|edit| &edit.value)
    }

    /// The conflict the note has, in whichever phase holds it.
    fn conflict_mut(&mut self) -> Option<&mut NoteConflict> {
        match &mut self.phase {
            SavePhase::Conflict(conflict) => Some(conflict),
            SavePhase::Gone(gone) => gone.conflict.as_mut(),
            SavePhase::Ready => None,
        }
    }

    fn conflict(&self) -> Option<&NoteConflict> {
        match &self.phase {
            SavePhase::Conflict(conflict) => Some(conflict),
            SavePhase::Gone(gone) => gone.conflict.as_ref(),
            SavePhase::Ready => None,
        }
    }

    /// Drop the note's conflict, keeping a gone file gone.
    fn take_conflict(&mut self) -> Option<NoteConflict> {
        match &mut self.phase {
            SavePhase::Conflict(_) => match std::mem::take(&mut self.phase) {
                SavePhase::Conflict(conflict) => Some(conflict),
                _ => None,
            },
            SavePhase::Gone(gone) => gone.conflict.take(),
            SavePhase::Ready => None,
        }
    }

    /// The file is where the note expects it again. A conflict the note
    /// found meanwhile stays.
    fn file_back(&mut self) {
        if let SavePhase::Gone(gone) = &mut self.phase {
            self.phase = gone
                .conflict
                .take()
                .map_or(SavePhase::Ready, SavePhase::Conflict);
        }
    }
}

/// Something that happens to a note's save.
#[derive(Debug)]
pub enum SaveEvent<'a> {
    /// The editor reported its text at buffer version `version`.
    Edited { version: usize, text: &'a str },
    /// You set the property `key` in the properties panel.
    PropertyEdited {
        key: &'a str,
        value: serde_json::Value,
    },
    /// A frame, or the time [`NoteSession::next_due`] gave: start the save
    /// due now. `awaiting` says the window waits for the note's document,
    /// so a pause in typing doesn't save yet.
    Tick { awaiting: bool },
    /// Mod-S, Try again or leaving the note: the next save starts at once.
    SaveSoon,
    /// Start the next write: the text when it changed, or else the waiting
    /// property edits.
    StartWrite,
    /// The write the last [`SaveEffect::Write`] handed out finished.
    Written(Written),
    /// The files changed on disk.
    FilesChanged,
    /// Take the file's text when it changed since Noura read it and the
    /// note has nothing unsaved, as when another program moved a note over
    /// it.
    Reread,
    /// What [`SaveEffect::Read`] found at the note's path.
    Read(ReadFor, Result<RawMarkdownRead, CoreError>),
    /// Restore: write the note back where its file was.
    Restore,
    /// What [`SaveEffect::Restore`] did.
    Restored(Result<RawMarkdownRead, CoreError>),
    /// Open the conflict review, or close it and keep editing.
    Review(bool),
    /// Ask for confirmation of a version, or take the question back with
    /// `None`.
    Choose(Option<ConflictChoice>),
    /// Keep the version you confirmed.
    Confirm,
    /// What [`SaveEffect::Resolve`] did with the version you confirmed.
    Resolved(ConflictChoice, Result<RawConflictResolveResult, CoreError>),
    /// Discard changes: drop the edits that aren't on disk.
    Discard,
    /// The note's document arrived from the collaboration sandbox.
    DocumentArrived(sync_protocol::types::Id),
    /// The note's text stopped living in its document, which last held
    /// `merged`. With `rejoin`, the note goes back to its document once
    /// what you typed past that is saved.
    LeftTextMode { merged: &'a str, rejoin: bool },
    /// The file moved to this path, as the tab followed it.
    Moved(&'a str),
}

/// Why [`SaveEffect::Read`] reads the note's file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadFor {
    /// To take the file's text, since the note has nothing unsaved.
    Reread,
    /// To learn whether the file went away, came back, or changed again
    /// during a conflict.
    Check,
    /// To show the file's newest version in the conflict review, after it
    /// changed while you chose.
    Conflict,
}

/// Something the app does for a note's save.
#[derive(Debug)]
pub enum SaveEffect {
    /// Carry out this write on a worker, or here when the save must finish
    /// first, and step [`SaveEvent::Written`] with its result. A text write
    /// carries the revision Noura last read, so it never overwrites an
    /// outside edit it hasn't seen.
    Write(Write),
    /// Read the file at the note's path, and step [`SaveEvent::Read`] with
    /// what it holds.
    Read(ReadFor),
    /// Write the note back where its file was, and step
    /// [`SaveEvent::Restored`] with the result.
    Restore(RawRestoreInput),
    /// Keep the version you confirmed, and step [`SaveEvent::Resolved`]
    /// with the result.
    Resolve(ConflictChoice, RawConflictResolveInput),
    /// Close the document that arrived: the note can't enter text mode
    /// now.
    CloseDocument(sync_protocol::types::Id),
    /// You changed the note: a preview tab stays open, and a leave that
    /// waits for the notes saves it first.
    Edited,
    /// What the note shows changed.
    Show,
    /// A save merged another app's edit of the text with your typing.
    Merged,
    /// A save is due at once: start it with [`SaveEvent::StartWrite`].
    StartWrite,
    /// The files changed while a write ran: look at the file again with
    /// [`SaveEvent::FilesChanged`].
    LookAgain,
    /// Restore found a file at the path again: look at it, as at another
    /// app's edit, with [`SaveEvent::FilesChanged`].
    CheckFile,
    /// Restore wrote the note's file back.
    Restored,
}

impl NoteSession {
    /// Move the note's save on by `event`, which happened at `now`, and
    /// return what the app must do for it.
    pub(crate) fn step(&mut self, event: SaveEvent<'_>, now: Instant) -> Vec<SaveEffect> {
        match event {
            SaveEvent::Edited { version, text } => self.edited(version, text, now),
            SaveEvent::PropertyEdited { key, value } => {
                if !self.has_property(key) {
                    return Vec::new();
                }
                self.queue_property(key.to_owned(), value);
                vec![SaveEffect::Edited]
            }
            SaveEvent::Tick { awaiting } => {
                if self.is_due(now, awaiting) {
                    self.start_write()
                } else {
                    Vec::new()
                }
            }
            SaveEvent::SaveSoon => {
                self.save_soon();
                Vec::new()
            }
            SaveEvent::StartWrite => self.start_write(),
            SaveEvent::Written(written) => self.finish_write(written, now),
            SaveEvent::FilesChanged => self.files_changed(),
            SaveEvent::Reread if self.is_unsaved() => Vec::new(),
            SaveEvent::Reread => vec![SaveEffect::Read(ReadFor::Reread)],
            SaveEvent::Read(ReadFor::Reread, read) => self.reread(read),
            SaveEvent::Read(ReadFor::Check, read) => self.checked(read, now),
            SaveEvent::Read(ReadFor::Conflict, read) => {
                if let Ok(read) = read {
                    self.conflicted(read.body, read.revision);
                }
                self.set_confirming(None);
                Vec::new()
            }
            SaveEvent::Restore => self.restore(),
            SaveEvent::Restored(restored) => self.restored(restored),
            SaveEvent::Review(reviewing) => shown(self.set_reviewing(reviewing)),
            SaveEvent::Choose(choice) => shown(self.set_confirming(choice)),
            SaveEvent::Confirm => self.confirm(),
            SaveEvent::Resolved(choice, resolved) => self.resolved(choice, resolved),
            SaveEvent::Discard => {
                // A running write lands after, so it waits.
                if !self.is_saving() {
                    self.discard();
                }
                Vec::new()
            }
            SaveEvent::DocumentArrived(rid) => {
                if !self.may_enter_text_mode() {
                    return vec![SaveEffect::CloseDocument(rid)];
                }
                self.enter_text_mode(rid);
                Vec::new()
            }
            SaveEvent::LeftTextMode { merged, rejoin } => {
                self.leave_text_mode(merged, rejoin, now);
                Vec::new()
            }
            SaveEvent::Moved(relative_path) => {
                self.moved_to(relative_path);
                Vec::new()
            }
        }
    }

    /// Whether the note has edits that aren't on disk yet, counting a save
    /// that's still running.
    pub fn is_unsaved(&self) -> bool {
        let pending = self.save.writing.is_some() || !self.save.property_edits.is_empty();
        if self.text_mode.is_some() {
            return pending;
        }
        self.text != self.body() || pending
    }

    /// Whether a save is running.
    pub fn is_saving(&self) -> bool {
        self.save.writing.is_some()
    }

    /// Why the last save failed, until a save succeeds.
    pub fn save_problem(&self) -> Option<&SaveProblem> {
        self.save.problem.as_ref()
    }

    /// Another app's edit of the text you typed in, in the same place,
    /// until you choose a version.
    pub fn conflict(&self) -> Option<&NoteConflict> {
        self.save.conflict()
    }

    /// Whether another program deleted the file while the note had
    /// unsaved edits. The note keeps its text and offers Restore.
    pub fn is_deleted(&self) -> bool {
        matches!(self.save.phase, SavePhase::Gone(_))
    }

    /// Why Restore didn't write the file back, until the next try.
    pub fn restore_problem(&self) -> Option<&str> {
        match &self.save.phase {
            SavePhase::Gone(gone) => gone.restore_problem.as_deref(),
            _ => None,
        }
    }

    /// Whether a change in the editor could put this note in text mode: a
    /// Markdown file whose text the editor holds as the file does.
    pub(crate) fn may_enter_text_mode(&self) -> bool {
        self.text_mode.is_none()
            && !self.text_file
            && !self.has_bom
            && !self.uses_crlf
            && matches!(self.save.phase, SavePhase::Ready)
    }

    /// When typing makes the next save due, for a client to wake up then.
    /// While the window waits for the note's document, `awaiting`, only
    /// [`SAVE_AT_LEAST_EVERY`] counts: a save that lands first would send
    /// your edit as a `file` operation, which conflicts with a document
    /// another device starts at the same time (sync-v2.md §22).
    pub(crate) fn next_due(&self, awaiting: bool) -> Option<Instant> {
        if self.save.writing.is_some()
            || matches!(self.save.next, NextSave::AfterEdit { .. })
            || !matches!(self.save.phase, SavePhase::Ready)
            || self.text_mode.is_some()
            || self.text == self.body()
        {
            return None;
        }
        let pause = self.save.last_edit? + SAVE_PAUSE;
        let interval = self.save.first_unsaved? + SAVE_AT_LEAST_EVERY;
        if awaiting {
            return Some(interval);
        }
        Some(pause.min(interval))
    }

    /// Whether a save should start at `now`: once typing paused for
    /// [`SAVE_PAUSE`], or [`SAVE_AT_LEAST_EVERY`] after the oldest unsaved
    /// edit, or at once for property edits, Mod-S and leaving the note.
    /// Never while a save runs, or while a failed save waits for the next
    /// edit. A failed property write holds back only the property edits.
    /// While the window waits for the note's document, `awaiting`, a pause
    /// doesn't save: see [`Self::next_due`].
    fn is_due(&self, now: Instant, awaiting: bool) -> bool {
        if self.save.writing.is_some() || matches!(self.save.next, NextSave::AfterEdit { .. }) {
            return false;
        }
        let properties_due = !self.save.property_edits.is_empty() && !self.save.properties_held;
        if self.text_mode.is_some() {
            return properties_due;
        }
        if !matches!(self.save.phase, SavePhase::Ready) {
            // Autosave waits for your choice, or for Restore. Try again
            // still looks, in case the file changed back.
            return self.save.next.at_once();
        }
        if self.text == self.body() {
            return properties_due;
        }
        self.save.next.at_once() || self.next_due(awaiting).is_some_and(|due| due <= now)
    }

    /// The editor reported its text at buffer version `version`, at `at`.
    fn edited(&mut self, version: usize, text: &str, at: Instant) -> Vec<SaveEffect> {
        self.version = version;
        if self.text == text {
            return Vec::new();
        }
        text.clone_into(&mut self.text);
        self.save.first_unsaved.get_or_insert(at);
        self.save.last_edit = Some(at);
        self.save.next = self.save.next.after_edit();
        self.save.properties_held = false;
        vec![SaveEffect::Edited]
    }

    /// Make the next save start at once.
    fn save_soon(&mut self) {
        self.save.next = NextSave::AtOnce;
        self.save.properties_held = false;
    }

    /// Hand the next write to the app: the text when it changed, or else
    /// the waiting property edits.
    fn start_write(&mut self) -> Vec<SaveEffect> {
        if self.save.writing.is_some() {
            return Vec::new();
        }
        if self.text != self.body() {
            let local = format!("{}{}", &self.base[..self.body_start], self.text);
            self.save.writing = Some(Writing {
                version: self.version,
                sent: self.text.clone(),
            });
            self.save.first_unsaved = None;
            self.save.last_edit = None;
            self.save.next = self.save.next.started();
            return vec![SaveEffect::Write(Write::Text(RawSaveInput {
                relative_path: self.relative_path.clone(),
                base_revision: self.revision.clone(),
                base_body: self.base.clone(),
                local_body: local,
            }))];
        }
        if self.save.property_edits.is_empty() {
            return Vec::new();
        }
        // The last edit of each property wins, and the file must still
        // hold the value the first one replaced.
        let mut properties = BTreeMap::new();
        let mut before = BTreeMap::new();
        for edit in &self.save.property_edits {
            properties.insert(edit.key.clone(), edit.value.clone());
            before
                .entry(edit.key.clone())
                .or_insert_with(|| edit.base.clone());
        }
        self.save.writing = Some(Writing {
            version: self.version,
            sent: self.text.clone(),
        });
        self.save.next = self.save.next.started();
        vec![SaveEffect::Write(Write::Properties {
            relative_path: self.relative_path.clone(),
            before,
            patch: ObjectPatch {
                title: None,
                body: None,
                properties,
                remove_properties: Vec::new(),
                // The write takes the revision of the file as it finds it.
                expected_revision: String::new(),
            },
            count: self.save.property_edits.len(),
        })]
    }

    /// Take the result of the write [`Self::start_write`] handed out. The
    /// files that changed while it ran need another look now.
    fn finish_write(&mut self, written: Written, now: Instant) -> Vec<SaveEffect> {
        let mut effects = Vec::new();
        if let Some(writing) = self.save.writing.take()
            && self.written(writing, written, now)
        {
            effects.push(SaveEffect::Merged);
        }
        if self.save.look_again {
            effects.push(SaveEffect::LookAgain);
        }
        effects
    }

    /// Take what the write of `writing` did. Returns whether the save
    /// merged another app's edit of the text with your typing. A change of
    /// the properties alone, such as a plugin's panel writes, leaves your
    /// text as it was.
    fn written(&mut self, writing: Writing, written: Written, now: Instant) -> bool {
        let Writing { version, sent } = writing;
        match written {
            Written::Text(Ok(RawSaveResult::Saved { current, .. })) => {
                let sent = in_whole_file(self.take_file(current), sent);
                self.saved(version, sent, None);
            }
            Written::Text(Ok(RawSaveResult::Merged { current, .. })) => {
                let sent = in_whole_file(self.take_file(current), sent);
                let merged = self.body().to_owned();
                let other_text = merged != sent;
                // The editor merges the outside edit in when it shows the
                // note. Until then the session's text carries it too, so a
                // save of edits made meanwhile can't take it out again.
                // Where they overlap, the edits typed meanwhile win, as in
                // the editor.
                self.text = if self.text == sent {
                    merged.clone()
                } else {
                    local_core::merge_text(&sent, &self.text, &merged)
                        .unwrap_or_else(|| std::mem::take(&mut self.text))
                };
                self.saved(version, sent, Some(merged));
                return other_text;
            }
            Written::Text(Ok(RawSaveResult::Conflict { current, .. })) => {
                tracing::info!("an outside edit changed the text a note's typing changed");
                self.conflicted(current.body, current.revision);
            }
            Written::Properties(Ok((count, read))) => {
                self.save
                    .property_edits
                    .drain(..count.min(self.save.property_edits.len()));
                let body = self.body().to_owned();
                let frontmatter = self.take_file(read);
                let body = in_whole_file(frontmatter.clone(), body);
                let sent = in_whole_file(frontmatter, sent);
                self.save.problem = None;
                if self.body() != body {
                    // The edits went into the file as another program left
                    // it, with an edit of its text that the editor merges
                    // in. A property write starts only while the editor's
                    // text is on disk, so `sent` is the text it replaced.
                    let merged = self.body().to_owned();
                    self.text = if self.text == sent {
                        merged.clone()
                    } else {
                        local_core::merge_text(&sent, &self.text, &merged)
                            .unwrap_or_else(|| std::mem::take(&mut self.text))
                    };
                    self.saved(version, sent, Some(merged));
                }
            }
            Written::PropertyChanged(key) => {
                tracing::warn!("a property edit met an outside edit of the same property");
                self.property_failed(format!(
                    "Another program changed \u{201c}{key}\u{201d} while you were editing it."
                ));
            }
            Written::Properties(Err(error)) => {
                tracing::warn!(code = %error.code, operation = %error.operation, "a property edit didn't save");
                self.property_failed(save_reason(&error));
            }
            Written::Text(Err(error)) if is_gone(&error) => {
                tracing::warn!(code = %error.code, operation = %error.operation, "a note's file is gone");
                self.gone(now);
            }
            Written::Text(Err(error)) => {
                tracing::warn!(code = %error.code, operation = %error.operation, "a note didn't save");
                self.save.problem = Some(SaveProblem {
                    reason: save_reason(&error),
                });
                self.save.next = self.save.next.failed();
                self.save.first_unsaved.get_or_insert(now);
            }
        }
        false
    }

    /// Take `read` as what the file holds now, as [`Self::take`] does. When
    /// the file lost its managed note and the editor shows it whole, the
    /// conflict review shows the file's whole text too.
    fn take_file(&mut self, read: RawMarkdownRead) -> Option<String> {
        let lost = self.take(read);
        if lost.is_some()
            && let Some(conflict) = self.save.conflict_mut()
        {
            conflict.shown.clone_from(&conflict.file);
        }
        lost
    }

    /// The file holds `sent`, the editor's text at `version`.
    fn saved(&mut self, version: usize, sent: String, merged: Option<String>) {
        self.save.phase = SavePhase::Ready;
        // Property edits still waiting keep the problem until they're
        // written, so a text save never hides a property edit that can't
        // go in.
        if self.save.property_edits.is_empty() {
            self.save.problem = None;
        }
        self.sync = Some(NoteSync {
            saved: (version, sent),
            merged,
        });
        // Edits made while the save ran wait their own turn.
        if self.text != self.body() && self.save.first_unsaved.is_none() {
            self.save.first_unsaved = self.save.last_edit;
        }
        self.reopen_if_fixed();
    }

    /// Another app changed the text you typed in: the file holds `file`
    /// at `revision`. Saves wait until you choose a version. The review
    /// opens the first time, and stays as you left it when the file
    /// changes again. A gone file stays gone.
    fn conflicted(&mut self, file: String, revision: String) {
        let shown = self.shown_part(&file).to_owned();
        let earlier = self.save.conflict();
        let conflict = NoteConflict {
            file,
            revision,
            shown,
            reviewing: earlier.is_none_or(|conflict| conflict.reviewing),
            confirming: earlier.and_then(|conflict| conflict.confirming),
            problem: None,
        };
        match &mut self.save.phase {
            SavePhase::Gone(gone) => gone.conflict = Some(conflict),
            phase => *phase = SavePhase::Conflict(conflict),
        }
        self.save.problem = Some(SaveProblem {
            reason: CONFLICT_REASON.to_owned(),
        });
    }

    /// Another program deleted the file, or moved a file Noura can't
    /// follow: the note keeps its text and offers Restore, and saves wait.
    fn gone(&mut self, now: Instant) {
        let restore_problem = match &mut self.save.phase {
            SavePhase::Gone(gone) => gone.restore_problem.take(),
            _ => None,
        };
        self.save.phase = SavePhase::Gone(Gone {
            restore_problem,
            conflict: None,
        });
        self.save.problem = Some(SaveProblem {
            reason: GONE_REASON.to_owned(),
        });
        self.save.first_unsaved.get_or_insert(now);
    }

    /// A property write failed: the property edits wait for the next edit
    /// or Try again, and text typed meanwhile keeps its schedule.
    fn property_failed(&mut self, reason: String) {
        self.save.problem = Some(SaveProblem { reason });
        self.save.properties_held = true;
    }

    /// Look at the file after the files changed on disk. A note with
    /// nothing unsaved takes what another app wrote, which the editor shows
    /// as an outside edit, as [`Self::take_reset`] tells it. A note with
    /// unsaved edits meets the other app's edit at its next save, and
    /// learns at once when its file went away or came back.
    fn files_changed(&mut self) -> Vec<SaveEffect> {
        if self.is_saving() {
            // The save's result tells whether it met an outside edit made
            // before it read the file; look again once it's in.
            self.save.look_again = true;
            return Vec::new();
        }
        self.save.look_again = false;
        if self.text_mode.is_some() {
            // The editor hears of the file's changes from the document.
            return Vec::new();
        }
        if !self.is_unsaved() {
            return vec![SaveEffect::Read(ReadFor::Reread)];
        }
        vec![SaveEffect::Read(ReadFor::Check)]
    }

    /// Take `read`, the file read again, when it changed since Noura read
    /// it and the note has nothing unsaved. The editor takes its text, as
    /// [`Self::take_reset`] tells it.
    fn reread(&mut self, read: Result<RawMarkdownRead, CoreError>) -> Vec<SaveEffect> {
        if self.is_unsaved() {
            return Vec::new();
        }
        let read = match read {
            Ok(read) => read,
            Err(error) => {
                tracing::warn!(code = %error.code, operation = %error.operation, "a note didn't open");
                return Vec::new();
            }
        };
        let fresh = Self::from_read(&self.relative_path, read);
        if fresh.revision == self.revision {
            return Vec::new();
        }
        self.replace_with(fresh);
        vec![SaveEffect::Show]
    }

    /// Take what the file at the note's path holds now, for a note with
    /// unsaved edits. A file that came back, or changed again during a
    /// conflict, saves at once.
    fn checked(
        &mut self,
        read: Result<RawMarkdownRead, CoreError>,
        now: Instant,
    ) -> Vec<SaveEffect> {
        let read = match read {
            Ok(read) => read,
            Err(error) if is_gone(&error) && !self.is_deleted() => {
                self.gone(now);
                return vec![SaveEffect::Show];
            }
            Err(_) => return Vec::new(),
        };
        if self.is_deleted() {
            // The file came back: its text meets your typing as another
            // app's edit would.
            self.save.file_back();
            self.save.problem = None;
            self.save_soon();
            return vec![SaveEffect::StartWrite];
        }
        match self.save.conflict() {
            // The review compares an older version of the file: look
            // again, in case the edits no longer meet.
            Some(conflict) if read.revision != conflict.revision => {
                self.save_soon();
                vec![SaveEffect::StartWrite]
            }
            // The next save, due once typing pauses, merges another app's
            // edit or finds a conflict.
            _ => Vec::new(),
        }
    }

    /// Write the note back where its file was, after another program
    /// deleted it. Saves run again afterwards. When a file is there again,
    /// nothing is written.
    fn restore(&mut self) -> Vec<SaveEffect> {
        let SavePhase::Gone(gone) = &mut self.save.phase else {
            return Vec::new();
        };
        gone.restore_problem = None;
        vec![SaveEffect::Restore(RawRestoreInput {
            relative_path: self.relative_path.clone(),
            body: format!("{}{}", &self.base[..self.body_start], self.text),
            uses_crlf: self.uses_crlf,
            has_bom: self.has_bom,
        })]
    }

    /// Take what Restore did.
    fn restored(&mut self, restored: Result<RawMarkdownRead, CoreError>) -> Vec<SaveEffect> {
        let restored = match restored {
            Ok(restored) => restored,
            Err(error) if error.code == "raw_markdown_exists" => {
                return vec![SaveEffect::CheckFile];
            }
            Err(error) => {
                tracing::warn!(code = %error.code, operation = %error.operation, "a note didn't restore");
                if let SavePhase::Gone(gone) = &mut self.save.phase {
                    gone.restore_problem = Some(save_reason(&error));
                }
                return Vec::new();
            }
        };
        self.save.file_back();
        self.save.problem = None;
        self.save.next = NextSave::OnSchedule;
        self.save.first_unsaved = None;
        self.save.last_edit = None;
        self.take_file(restored);
        self.sync = Some(NoteSync {
            saved: (self.version, self.text.clone()),
            merged: None,
        });
        self.reopen_if_fixed();
        vec![SaveEffect::Restored]
    }

    /// Ask for confirmation of `choice`, or take the question back with
    /// `None`. Returns whether the note has a conflict.
    fn set_confirming(&mut self, choice: Option<ConflictChoice>) -> bool {
        let Some(conflict) = self.save.conflict_mut() else {
            return false;
        };
        conflict.confirming = choice;
        if choice.is_some() {
            conflict.reviewing = true;
        }
        conflict.problem = None;
        true
    }

    /// Open or close the conflict review. Closing it drops a choice
    /// waiting for confirmation.
    fn set_reviewing(&mut self, reviewing: bool) -> bool {
        let Some(conflict) = self.save.conflict_mut() else {
            return false;
        };
        conflict.reviewing = reviewing;
        conflict.confirming = None;
        true
    }

    /// Keep the version you confirmed. Both choices first save the version
    /// they replace as a recovery snapshot in the workspace's history
    /// folder: Use my version writes your text over the file, and Use the
    /// file's version shows the file's text in the note. Saves then run
    /// again. When the file changed once more meanwhile, the review shows
    /// its newest version and you choose again.
    fn confirm(&self) -> Vec<SaveEffect> {
        let Some(conflict) = self.save.conflict() else {
            return Vec::new();
        };
        let Some(choice) = conflict.confirming else {
            return Vec::new();
        };
        vec![SaveEffect::Resolve(
            choice,
            RawConflictResolveInput {
                relative_path: self.relative_path.clone(),
                current_revision: conflict.revision.clone(),
                local_body: self.mine_over(&conflict.file),
                resolution: match choice {
                    ConflictChoice::Mine => ConflictResolution::ReplaceExternal,
                    ConflictChoice::File => ConflictResolution::UseExternal,
                },
            },
        )]
    }

    /// Take what keeping the version you confirmed did.
    fn resolved(
        &mut self,
        choice: ConflictChoice,
        resolved: Result<RawConflictResolveResult, CoreError>,
    ) -> Vec<SaveEffect> {
        match resolved {
            Ok(resolved) => {
                self.save.take_conflict();
                self.save.problem = None;
                self.save.next = NextSave::OnSchedule;
                let lost = self.take_file(resolved.current).is_some();
                match choice {
                    // The file holds your text now. When it holds no
                    // managed note anymore, the editor shows all of it,
                    // with the properties another app broke.
                    ConflictChoice::Mine => {
                        if lost {
                            self.text = self.body().to_owned();
                        }
                        self.sync = Some(NoteSync {
                            saved: (self.version, self.text.clone()),
                            merged: None,
                        });
                    }
                    ConflictChoice::File => {
                        self.text = self.body().to_owned();
                        self.reset = Some(self.text.clone());
                        self.save.first_unsaved = None;
                        self.save.last_edit = None;
                    }
                }
                self.reopen_if_fixed();
                Vec::new()
            }
            Err(error) if error.code == "revision_conflict" => {
                tracing::info!("the file changed again during conflict review");
                vec![SaveEffect::Read(ReadFor::Conflict)]
            }
            Err(error) => {
                tracing::warn!(code = %error.code, operation = %error.operation, "a conflict didn't resolve");
                if let Some(conflict) = self.save.conflict_mut() {
                    conflict.confirming = None;
                    conflict.problem = Some(save_reason(&error));
                }
                Vec::new()
            }
        }
    }

    /// Your version as the whole file: your text after the frontmatter of
    /// `file`, the file's version, so a property another app changed
    /// stays. A file that lost its frontmatter gets the one Noura read.
    fn mine_over(&self, file: &str) -> String {
        if self.whole_file {
            return self.text.clone();
        }
        let frontmatter = match local_core::frontmatter_end(file) {
            Some(end) => &file[..end],
            None => &self.base[..self.body_start],
        };
        format!("{frontmatter}{}", self.text)
    }

    /// Drop the edits that aren't on disk, leaving the file as it is. The
    /// editor drops them too, as [`Self::take_reset`] tells it, in case the
    /// note stays open. A gone file stays gone.
    fn discard(&mut self) {
        if let Some(conflict) = self.save.take_conflict() {
            // The file holds another app's version now, which the note
            // shows.
            self.read(conflict.file, conflict.revision);
        }
        if self.text != self.body() {
            self.text = self.body().to_owned();
            self.reset = Some(self.text.clone());
            self.sync = None;
        }
        self.save.property_edits.clear();
        self.save.problem = None;
        self.save.next = NextSave::OnSchedule;
        self.save.properties_held = false;
        self.save.first_unsaved = None;
        self.save.last_edit = None;
    }

    /// Queue `value` for the property `key`, over the value the panel
    /// shows for it now.
    fn queue_property(&mut self, key: String, value: serde_json::Value) {
        let base = match self
            .save
            .property_edits
            .iter()
            .rev()
            .find(|edit| edit.key == key)
        {
            Some(earlier) => Some(earlier.value.clone()),
            None => self
                .managed
                .as_ref()
                .and_then(|managed| managed.properties.get(&key).cloned()),
        };
        self.save
            .property_edits
            .push(PropertyEdit { key, value, base });
        self.save.next = self.save.next.after_edit();
        self.save.properties_held = false;
    }

    /// The note's text lives in the document of `rid` from now on.
    fn enter_text_mode(&mut self, rid: sync_protocol::types::Id) {
        self.text_mode = Some(rid);
        self.save.first_unsaved = None;
        self.save.last_edit = None;
    }

    /// The note's text stopped living in its document, which last held
    /// `merged`. Text you typed past that is unsaved, and the next save
    /// meets whatever the file holds now. With `rejoin`, the note goes back
    /// to its document once that's done.
    fn leave_text_mode(&mut self, merged: &str, rejoin: bool, now: Instant) {
        self.text_mode = None;
        self.attach = rejoin;
        self.base.truncate(self.body_start);
        self.base.push_str(merged);
        if self.text != merged {
            self.save.first_unsaved = Some(now);
            self.save.last_edit = Some(now);
            self.save_soon();
        }
    }

    /// Follow the file to `relative_path`. A move that turns a plain-text
    /// or code file into a Markdown file, or the other way, as when the
    /// name field renames `LICENSE` to `LICENSE.md`, shows the file as its
    /// new kind once nothing is unsaved, as [`Self::reopen_if_fixed`] says.
    /// Noura's own renames and moves save first, so that's at once. The
    /// window asks for the note's document again at its new path.
    fn moved_to(&mut self, relative_path: &str) {
        relative_path.clone_into(&mut self.relative_path);
        self.attach = true;
        self.reopen_if_fixed();
    }
}

/// [`SaveEffect::Show`] when `changed`.
fn shown(changed: bool) -> Vec<SaveEffect> {
    if changed {
        vec![SaveEffect::Show]
    } else {
        Vec::new()
    }
}

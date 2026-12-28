//! The activity log and per-run undo.
//!
//! A run's tool calls change the workspace through the engine like any
//! other caller. While a [`RunScope`] is open on a thread, every file
//! change that thread makes through the engine is logged first: the bytes
//! the change replaces or deletes are copied to `.noura/undo/<run-id>/`,
//! named by their revision, and a change line naming the path, the object,
//! the revisions before and after and the call's key lands in the run's
//! record. Only then does the change itself reach the disk. A change that
//! can't be logged doesn't happen.
//!
//! [`WorkspaceEngine::undo_run`] reverses a run's changes, newest first,
//! each one only while its file still holds what the run left there. A
//! file that changed after the run keeps its bytes and its line says
//! `kept`. The record says `undo: undoing` until the last line is settled,
//! so an undo a quit cut short finishes the next time, and a line already
//! settled is never reversed twice.
//!
//! Undo copies never leave this device as workspace files: sync, the
//! scanners, plugins and the MCP server never reach `.noura`. Retention
//! removes a run's folder 30 days after its last copy, or sooner, oldest
//! first, once the folders pass 500 MB, and marks the run `undo: expired`.

use std::{
    thread::ThreadId,
    time::{Duration, SystemTime},
};

use super::*;
use workspace_format::{
    orb::{self, UndoState},
    run_log::{Change, ChangeKind, ChangeState, LogLine, RunLog},
};

/// The folder that holds each run's undo copies, one folder per run.
pub const UNDO_FOLDER: &str = ".noura/undo";

/// How long a run's undo copies stay after its last change.
pub const UNDO_KEPT_FOR: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// How much the undo folders may hold before the oldest go.
pub const UNDO_MAX_BYTES: u64 = 500 * 1024 * 1024;

/// The operation every read and write under [`UNDO_FOLDER`] runs as: the
/// only one, with Noura's other internal ones, that reaches it.
const OPERATION: &str = "run_undo";

/// The operation run records and the files an undo restores run as,
/// which never reaches `.noura`.
const RESTORE: &str = "run_undo_restore";

/// A run's tool call, as the engine logs the changes it makes.
#[derive(Debug, Clone)]
pub(super) struct RunScope {
    run: String,
    key: String,
    /// Where the run's record is, found when the scope opened.
    record: String,
    /// The run's chat, and what it read that not everyone reads, once
    /// [`WorkspaceEngine::scope_reads`] names them.
    chat: Option<String>,
    sources: Vec<Source>,
}

/// Keeps a [`RunScope`] open on this thread until it drops.
pub struct RunScopeGuard<'a> {
    engine: &'a WorkspaceEngine,
    thread: ThreadId,
}

impl Drop for RunScopeGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut scopes) = self.engine.run_scopes.lock() {
            scopes.remove(&self.thread);
        }
    }
}

/// What an undo did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UndoReport {
    /// The files it put back as they were before the run, by path.
    pub undone: Vec<String>,
    /// The files that changed after the run and kept their bytes.
    pub kept: Vec<String>,
}

/// A change line written before its change, to take back when the change
/// itself fails.
pub(super) struct LoggedChange {
    record: String,
    run: String,
    line: String,
}

impl WorkspaceEngine {
    /// Log every change this thread makes through the engine until the
    /// guard drops as a change of the run `run`'s call whose idempotency
    /// key is `key`. `record` is where the caller last saw the run's
    /// record; a record that moved since is found by its ID.
    pub fn open_run_scope(
        &self,
        run: &str,
        key: &str,
        record: Option<&str>,
    ) -> Result<RunScopeGuard<'_>> {
        let record = self.run_record_path(run, record)?;
        let thread = std::thread::current().id();
        self.run_scopes
            .lock()
            .map_err(|_| lock_error(OPERATION))?
            .insert(
                thread,
                RunScope {
                    run: run.to_owned(),
                    key: key.to_owned(),
                    record,
                    chat: None,
                    sources: Vec::new(),
                },
            );
        Ok(RunScopeGuard {
            engine: self,
            thread,
        })
    }

    /// Name the chat of the scope open on this thread and the restricted
    /// folders its run read. Each file it writes that more people read then
    /// stays on this computer, marked before the write.
    pub fn scope_reads(&self, chat: &str, sources: Vec<Source>) {
        if let Ok(mut scopes) = self.run_scopes.lock()
            && let Some(scope) = scopes.get_mut(&std::thread::current().id())
        {
            scope.chat = Some(chat.to_owned());
            scope.sources = sources;
        }
    }

    /// Mark what a change of `relative` puts elsewhere: the run's record
    /// names the file, and the file may quote what the run read.
    fn mark_change(&self, scope: &RunScope, relative: &str, after: Option<&[u8]>) -> Result<()> {
        let split = |path: &str| {
            path.rsplit_once('/').map_or_else(
                || (String::new(), path.to_owned()),
                |(folder, name)| (folder.to_owned(), name.to_owned()),
            )
        };
        let mut named = self.sources_of(relative);
        if !named.is_empty()
            && let Some(chat) = &scope.chat
        {
            named = self.unshared_in(self.chat_folder(chat).ok().as_deref(), &named);
        }
        if named
            .iter()
            .any(|source| self.reaches_more(source, &scope.record))
        {
            let (folder, name) = split(&scope.record);
            self.keep_here(&folder, &name, scope.chat.as_deref(), &named)?;
        }
        match after {
            Some(after) => self.mark_run_text(relative, after, &scope.sources),
            None => Ok(()),
        }
    }

    /// Has the file at `relative` wait for your answer when `bytes`, about
    /// to be written there, may quote what a run read in `sources` and more
    /// people read the file. What you chose to sync there asks no more.
    pub(super) fn mark_run_text(
        &self,
        relative: &str,
        bytes: &[u8],
        sources: &[Source],
    ) -> Result<()> {
        let sources = &self.unshared_at(relative, sources);
        if !sources.iter().any(|s| self.reaches_more(s, relative)) {
            return Ok(());
        }
        let name = relative.rsplit('/').next().unwrap_or(relative);
        self.keep_here(here::parent(relative), name, None, sources)?;
        self.note_read(relative, Some(bytes), sources)
    }

    /// The run and the call key of the scope open on this thread.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(super) fn run_scope_ids(&self) -> Option<(String, String)> {
        self.run_scope().map(|scope| (scope.run, scope.key))
    }

    /// Take back the line this thread's call logged for a change of
    /// `relative` from `before` to `after` that never landed, as when a
    /// quit came between the line and the write. The write that follows
    /// logs it again. Called under the write lock.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(super) fn forget_unapplied_change(
        &self,
        relative: &str,
        before: Option<&str>,
        after: Option<&str>,
    ) -> Result<()> {
        let Some(scope) = self.run_scope() else {
            return Ok(());
        };
        let relative = relative.replace('\\', "/");
        self.update_run_record_locked(&scope.run, &scope.record, |record| {
            let mut log = RunLog::parse(&record.body);
            let count = log.lines.len();
            log.lines.retain(|line| {
                !matches!(line, LogLine::Change(change)
                    if change.key == scope.key
                        && change.path == relative
                        && change.before.as_deref() == before
                        && change.after.as_deref() == after
                        && change.state == ChangeState::Done)
            });
            if log.lines.len() != count {
                record.body = log.serialize();
            }
        })?;
        Ok(())
    }

    fn run_scope(&self) -> Option<RunScope> {
        self.run_scopes
            .lock()
            .ok()?
            .get(&std::thread::current().id())
            .cloned()
    }

    /// Where the run record `id` is: at `hint` while that file holds it,
    /// otherwise wherever the index finds it.
    pub fn run_record_path(&self, id: &str, hint: Option<&str>) -> Result<String> {
        if let Some(hint) = hint
            && self.read_run_record_at(id, hint).is_ok()
        {
            return Ok(hint.to_owned());
        }
        Ok(self.read_canonical_object(id, OPERATION)?.0.relative_path)
    }

    /// The record `id` in the file at `relative`, with the file's bytes.
    fn read_run_record_at(&self, id: &str, relative: &str) -> Result<(WorkspaceObject, Vec<u8>)> {
        let path = resolve_for_write(&self.root, relative, RESTORE)?;
        let bytes = read_downloaded(&path, relative, RESTORE)?;
        match markdown::parse_markdown(relative, &bytes) {
            ParsedMarkdown::Managed(object)
                if object.id == id && object.object_type == orb::ORB_RUN_TYPE =>
            {
                Ok((object, bytes))
            }
            _ => Err(CoreError::new(
                "run_record_not_found",
                ErrorCategory::Validation,
                "The file no longer holds the run's record",
                OPERATION,
            )),
        }
    }

    /// Change the run record `id`, found at `hint` or by its ID, with
    /// `edit`, and write it once its bytes are on disk. Unlike other
    /// object writes this reads the file it changes, not the index, so it
    /// works while the index refuses writes, as chat writes do: an index
    /// that can't follow catches up on the next read. Returns the record
    /// as written.
    pub fn update_run_record(
        &self,
        id: &str,
        hint: Option<&str>,
        edit: impl FnOnce(&mut WorkspaceObject),
    ) -> Result<WorkspaceObject> {
        let relative = self.run_record_path(id, hint)?;
        let _guard = self.write_lock(OPERATION)?;
        self.update_run_record_locked(id, &relative, edit)
    }

    /// [`Self::update_run_record`] at `relative`, by a thread that holds
    /// the write lock.
    fn update_run_record_locked(
        &self,
        id: &str,
        relative: &str,
        edit: impl FnOnce(&mut WorkspaceObject),
    ) -> Result<WorkspaceObject> {
        let (mut object, current) = self.read_run_record_at(id, relative)?;
        let before = object.clone();
        edit(&mut object);
        if object == before {
            object.revision = markdown::revision(&current);
            return Ok(object);
        }
        object.updated = Some(now_rfc3339());
        let bytes = orb::orb_registry()
            .serialize_over(&current, &object)
            .map_err(markdown::serialize_error)?;
        let revision = markdown::revision(&bytes);
        self.expect_own_write(relative, Some(&revision));
        atomic_write_checked(
            &self.root,
            Path::new(relative),
            &bytes,
            Some(&markdown::revision(&current)),
            OPERATION,
        )
        .inspect_err(|_| self.forget_own_write(relative))?;
        let parsed = markdown::parse_markdown(relative, &bytes);
        // The record keeps its path and its ID, so an index that can't
        // follow is only behind on this file: it catches up on a later
        // read, and other reads don't have to walk the workspace for it,
        // as they would while the whole index is marked stale.
        if self.index_file(relative, &bytes, &parsed).is_err()
            && let Ok(mut stale) = self.stale_records.lock()
        {
            stale.insert(relative.to_owned());
        }
        if let ParsedMarkdown::Managed(written) = parsed {
            object = written;
        }
        object.revision = revision.clone();
        self.emit(
            "object:updated",
            EventSource::Application,
            serde_json::json!({"id": id, "type": orb::ORB_RUN_TYPE, "path": relative, "revision": revision}),
        );
        Ok(object)
    }

    /// Put the file at `relative`, which holds `bytes`, in the index.
    fn index_file(&self, relative: &str, bytes: &[u8], parsed: &ParsedMarkdown) -> Result<()> {
        let destination = self.root.join(relative);
        self.index
            .lock()
            .map_err(|_| lock_error(OPERATION))
            .and_then(|mut index| {
                index.upsert_markdown(relative, bytes, stamp_at(&destination), parsed)
            })
    }

    /// The run records whose last write the index couldn't record.
    pub(super) fn stale_record_paths(&self) -> HashSet<String> {
        self.stale_records
            .lock()
            .map(|stale| stale.clone())
            .unwrap_or_default()
    }

    /// Bring the index in line with the run records it couldn't follow,
    /// as far as it lets: a record it still refuses waits for the next
    /// read, and one that left its path waits for the next walk.
    pub(super) fn reindex_stale_records(&self) {
        let Ok(mut stale) = self.stale_records.lock() else {
            return;
        };
        if stale.is_empty() {
            return;
        }
        stale.retain(|relative| {
            let Ok(path) = resolve_for_write(&self.root, relative, RESTORE) else {
                return false;
            };
            let Ok(bytes) = std::fs::read(&path) else {
                self.dirty.store(true, Ordering::SeqCst);
                return false;
            };
            let parsed = markdown::parse_markdown(relative, &bytes);
            self.index_file(relative, &bytes, &parsed).is_err()
        });
    }

    /// Log the change of the file at `relative` from `before` to `after`,
    /// either of which may be missing, when this thread works for a run:
    /// copy `before` to the run's undo folder and add the change's line to
    /// its record. Called under the write lock, before the change. Returns
    /// the line, for [`Self::unlog_change`] when the change fails.
    pub(super) fn log_change(
        &self,
        relative: &str,
        before: Option<&[u8]>,
        after: Option<&[u8]>,
    ) -> Result<Option<LoggedChange>> {
        let Some(scope) = self.run_scope() else {
            return Ok(None);
        };
        let relative = relative.replace('\\', "/");
        // The run's own record, and Noura's own folder, aren't the run's
        // changes.
        if relative == scope.record || !workspace_format::run_log::valid_change_path(&relative) {
            return Ok(None);
        }
        let kind = match (before, after) {
            (None, Some(_)) => ChangeKind::Created,
            (Some(_), Some(_)) => ChangeKind::Edited,
            (Some(_), None) => ChangeKind::Deleted,
            (None, None) => return Ok(None),
        };
        let waits = before.map(|_| self.waits_in(&relative));
        self.mark_change(&scope, &relative, after)?;
        let object =
            [after, before]
                .into_iter()
                .flatten()
                .find_map(|bytes| match markdown::parse_markdown(&relative, bytes) {
                    ParsedMarkdown::Managed(object) => Some(object.id),
                    _ => None,
                });
        let folder = self.undo_folder(&scope.run)?;
        create_folders(&folder, OPERATION)?;
        let before_revision = before.map(markdown::revision);
        if let (Some(bytes), Some(revision)) = (before, &before_revision) {
            self.write_undo_copy(&scope.run, revision, bytes)?;
            // An undo brings back what waited for your answer.
            if let Some(waits) = waits.filter(|waits| !waits.is_empty())
                && let Ok(waits) = serde_json::to_vec(&waits)
            {
                let relative = undo_waits(&scope.run, revision);
                atomic_write(&self.root, Path::new(&relative), &waits, OPERATION)?;
            }
        }
        let change = Change {
            kind,
            path: relative,
            object,
            before: before_revision,
            after: after.map(markdown::revision),
            key: scope.key.clone(),
            state: ChangeState::Done,
        };
        let line = change.to_line();
        self.update_run_record_locked(&scope.run, &scope.record, |record| {
            let mut log = RunLog::parse(&record.body);
            log.lines.push(LogLine::Change(change));
            record.body = log.serialize();
        })?;
        #[cfg(any(test, feature = "test-hooks"))]
        self.run_change_logged();
        Ok(Some(LoggedChange {
            record: scope.record,
            run: scope.run,
            line,
        }))
    }

    /// Take back the line of a change that didn't happen. The line only
    /// says more than happened, which undo finds harmless, so a failure
    /// here only warns.
    pub(super) fn unlog_change(&self, logged: Option<LoggedChange>) {
        let Some(logged) = logged else {
            return;
        };
        let taken = self.update_run_record_locked(&logged.run, &logged.record, |record| {
            let mut log = RunLog::parse(&record.body);
            if let Some(at) = log.lines.iter().rposition(|line| match line {
                LogLine::Change(change) => change.to_line() == logged.line,
                _ => false,
            }) {
                log.lines.remove(at);
            }
            record.body = log.serialize();
        });
        if let Err(error) = taken {
            tracing::warn!(code = %error.code, "a run record kept the line of a change that failed");
        }
    }

    /// The undo folder of the run `run`, inside the workspace.
    fn undo_folder(&self, run: &str) -> Result<PathBuf> {
        if !valid_object_id(run, orb::ORB_RUN_TYPE) {
            return Err(CoreError::validation(
                "invalid_object_id",
                "The run ID is invalid",
                OPERATION,
            ));
        }
        resolve_for_write(&self.root, &format!("{UNDO_FOLDER}/{run}"), OPERATION)
    }

    /// The folder holding the run `run`'s undo copies, inside this
    /// workspace's `.noura/undo`.
    pub fn undo_folder_path(&self, run: &str) -> Result<PathBuf> {
        self.undo_folder(run)
    }

    /// Whether this device holds the run `run`'s undo copies.
    pub fn has_undo_folder(&self, run: &str) -> bool {
        self.undo_folder(run).is_ok_and(|folder| folder.is_dir())
    }

    /// Keep `bytes`, whose revision is `revision`, in the run's undo
    /// folder, once.
    fn write_undo_copy(&self, run: &str, revision: &str, bytes: &[u8]) -> Result<()> {
        let relative = format!("{UNDO_FOLDER}/{run}/{revision}");
        let path = resolve_for_write(&self.root, &relative, OPERATION)?;
        if std::fs::read(&path).is_ok_and(|kept| markdown::revision(&kept) == revision) {
            return Ok(());
        }
        atomic_write_checked(&self.root, Path::new(&relative), bytes, None, OPERATION)
    }

    /// The bytes the run's undo folder keeps for `revision`, when they are
    /// there and whole.
    fn undo_copy(&self, run: &str, revision: &str) -> Option<Vec<u8>> {
        let relative = format!("{UNDO_FOLDER}/{run}/{revision}");
        let path = resolve_for_write(&self.root, &relative, OPERATION).ok()?;
        let bytes = std::fs::read(path).ok()?;
        (markdown::revision(&bytes) == revision).then_some(bytes)
    }

    /// Reverse the changes of the run `id`, whose record is at `hint` or
    /// found by its ID, newest first. A change is reversed only while its
    /// file holds what the run left there; a file that changed since stays
    /// as it is and its line says `kept`. Each settled line reaches the
    /// record before the next change, so an undo that stops halfway
    /// finishes when called again, and one that finished changes nothing.
    ///
    /// Fails with `run_running` while the run runs, `run_log_malformed`
    /// when a line of its record breaks the format, and `run_undo_expired`
    /// when this device no longer holds its undo copies.
    pub fn undo_run(&self, id: &str, hint: Option<&str>) -> Result<UndoReport> {
        let relative = self.run_record_path(id, hint)?;
        let (record, _) = self.read_run_record_at(id, &relative)?;
        let run = orb::read_orb_run(&record).map_err(|problem| {
            CoreError::new(
                "run_record_invalid",
                ErrorCategory::Parse,
                format!("The run record is invalid: {problem}"),
                OPERATION,
            )
        })?;
        let log = RunLog::parse(&run.log);
        if log.is_malformed() {
            return Err(CoreError::new(
                "run_log_malformed",
                ErrorCategory::Parse,
                "This run's record has lines Noura can't read, so it can't be undone",
                OPERATION,
            ));
        }
        let changes: Vec<Change> = log.changes().cloned().collect();
        let mut report = UndoReport::default();
        for change in &changes {
            match change.state {
                ChangeState::Undone => report.undone.push(change.path.clone()),
                ChangeState::Kept => report.kept.push(change.path.clone()),
                ChangeState::Done => {}
            }
        }
        let open = changes
            .iter()
            .any(|change| change.state == ChangeState::Done);
        if !open && run.undo != Some(UndoState::Undoing) {
            return Ok(report);
        }
        if run.status == orb::RunStatus::Running {
            return Err(CoreError::new(
                "run_running",
                ErrorCategory::Conflict,
                "The run is still running",
                OPERATION,
            ));
        }
        if run.undo == Some(UndoState::Expired) || !self.has_undo_folder(id) {
            return Err(CoreError::new(
                "run_undo_expired",
                ErrorCategory::Validation,
                "This device no longer keeps what this run changed",
                OPERATION,
            ));
        }
        if run.undo != Some(UndoState::Undoing) {
            self.update_run_record(id, Some(&relative), |record| {
                set_undo(record, Some(UndoState::Undoing));
            })?;
            self.undo_step()?;
        }
        for (index, change) in changes.iter().enumerate().rev() {
            if change.state != ChangeState::Done {
                continue;
            }
            let settled = self.reverse(id, change)?;
            self.undo_step()?;
            self.update_run_record(id, Some(&relative), |record| {
                let mut log = RunLog::parse(&record.body);
                if let Some(LogLine::Change(line)) = log
                    .lines
                    .iter_mut()
                    .filter(|line| matches!(line, LogLine::Change(_)))
                    .nth(index)
                    && line == change
                {
                    line.state = settled;
                }
                record.body = log.serialize();
            })?;
            match settled {
                ChangeState::Kept => report.kept.insert(0, change.path.clone()),
                _ => report.undone.insert(0, change.path.clone()),
            }
            self.undo_step()?;
        }
        self.update_run_record(id, Some(&relative), |record| {
            set_undo(record, Some(UndoState::Undone));
        })?;
        Ok(report)
    }

    /// Reverse `change` of the run `run` when its file still holds what
    /// the run left there, and say how the change settled.
    fn reverse(&self, run: &str, change: &Change) -> Result<ChangeState> {
        let relative = change.path.as_str();
        let path = resolve_for_write(&self.root, relative, RESTORE)?;
        let guard = self.write_lock(OPERATION)?;
        let current = match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => Some(markdown::revision(&read_downloaded(
                &path, relative, OPERATION,
            )?)),
            Ok(_) => return Ok(ChangeState::Kept),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(CoreError::io(error, OPERATION, Some(relative))),
        };
        // Already as it was: reversed by an undo a quit cut short, or the
        // change never happened.
        if current == change.before {
            return Ok(ChangeState::Undone);
        }
        if current != change.after {
            return Ok(ChangeState::Kept);
        }
        match &change.before {
            None => {
                self.expect_own_write(relative, None);
                self.discard(&path, relative, OPERATION)
                    .inspect_err(|_| self.forget_own_write(relative))?;
            }
            Some(before) => {
                let Some(bytes) = self.undo_copy(run, before) else {
                    return Err(CoreError::new(
                        "run_undo_expired",
                        ErrorCategory::Validation,
                        "This device no longer keeps what this run changed",
                        OPERATION,
                    ));
                };
                // A deleted object that came back elsewhere, as from the
                // trash, keeps its place.
                if change.after.is_none()
                    && let Some(object) = &change.object
                    && self
                        .get_object(object)
                        .ok()
                        .flatten()
                        .is_some_and(|found| found.relative_path != relative)
                {
                    return Ok(ChangeState::Kept);
                }
                let waits = std::fs::read(self.root.join(undo_waits(run, before))).ok();
                let waits = waits.and_then(|waits| serde_json::from_slice(&waits).ok());
                if let Some(waits) = waits {
                    self.note_again(relative, &bytes, &waits)?;
                }
                self.expect_own_write(relative, Some(before));
                atomic_write_checked(
                    &self.root,
                    Path::new(relative),
                    &bytes,
                    change.after.as_deref(),
                    OPERATION,
                )
                .inspect_err(|_| self.forget_own_write(relative))?;
                self.wrote_typed(relative);
            }
        }
        drop(guard);
        self.reconcile_after_change(OPERATION, Some(&[relative.to_owned()]));
        self.announce_own_change(&[relative]);
        Ok(ChangeState::Undone)
    }

    /// Remove the undo folders past [`UNDO_KEPT_FOR`] at `now`, then the
    /// oldest until the rest hold at most [`UNDO_MAX_BYTES`], and mark each
    /// of their runs `undo: expired` first. Returns the runs whose folders
    /// went.
    pub fn expire_undo_folders(&self, now: SystemTime) -> Result<Vec<String>> {
        self.expire_undo_folders_within(now, UNDO_KEPT_FOR, UNDO_MAX_BYTES)
    }

    /// [`Self::expire_undo_folders`] with other limits, for tests.
    pub fn expire_undo_folders_within(
        &self,
        now: SystemTime,
        kept_for: Duration,
        max_bytes: u64,
    ) -> Result<Vec<String>> {
        let root = resolve_for_write(&self.root, UNDO_FOLDER, OPERATION)?;
        let entries = match std::fs::read_dir(&root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(CoreError::io(error, OPERATION, Some(UNDO_FOLDER))),
        };
        // Each run's folder, with when it last changed and its size.
        let mut folders = Vec::new();
        for entry in entries.flatten() {
            let Some(run) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if !metadata.is_dir() || !valid_object_id(&run, orb::ORB_RUN_TYPE) {
                continue;
            }
            let (mut newest, mut size) = (metadata.modified().unwrap_or(UNIX_EPOCH), 0u64);
            for file in std::fs::read_dir(entry.path())
                .into_iter()
                .flatten()
                .flatten()
            {
                if let Ok(metadata) = file.metadata() {
                    size += metadata.len();
                    newest = newest.max(metadata.modified().unwrap_or(UNIX_EPOCH));
                }
            }
            folders.push((newest, run, size));
        }
        folders.sort();
        let mut total: u64 = folders.iter().map(|(_, _, size)| size).sum();
        let mut expired = Vec::new();
        for (newest, run, size) in folders {
            let old = now.duration_since(newest).is_ok_and(|age| age > kept_for);
            if !old && total <= max_bytes {
                continue;
            }
            total = total.saturating_sub(size);
            let marked = self.update_run_record(&run, None, |record| {
                set_undo(record, Some(UndoState::Expired));
            });
            if let Err(error) = marked
                && error.code != "object_not_found"
            {
                tracing::warn!(code = %error.code, "a run's undo copies stayed");
                continue;
            }
            let folder = self.undo_folder(&run)?;
            std::fs::remove_dir_all(&folder)
                .map_err(|error| CoreError::io(error, OPERATION, folder.to_str()))?;
            sync_parent(&folder, OPERATION)?;
            expired.push(run);
        }
        Ok(expired)
    }

    /// Fail an undo after a set number of its steps, as a quit would stop
    /// it: each step that changes a file or the record counts.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn stop_undo_after(&self, steps: Option<usize>) {
        if let Ok(mut fault) = self.undo_fault.lock() {
            *fault = steps.map(|steps| (steps, 0));
        }
    }

    /// Count one step of an undo, and stop it when a test asked.
    fn undo_step(&self) -> Result<()> {
        #[cfg(any(test, feature = "test-hooks"))]
        if let Ok(mut fault) = self.undo_fault.lock()
            && let Some((limit, taken)) = fault.as_mut()
        {
            *taken += 1;
            if *taken >= *limit {
                *fault = None;
                return Err(CoreError::new(
                    "run_undo_stopped",
                    ErrorCategory::Transient,
                    "The undo stopped",
                    OPERATION,
                ));
            }
        }
        Ok(())
    }

    /// How many changes runs logged, for tests that check each landed
    /// before its tool answered.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn run_changes_logged(&self) -> u64 {
        self.run_changes_logged.load(Ordering::SeqCst)
    }

    #[cfg(any(test, feature = "test-hooks"))]
    fn run_change_logged(&self) {
        self.run_changes_logged.fetch_add(1, Ordering::SeqCst);
    }
}

/// Set a run record's `undo`.
fn set_undo(record: &mut WorkspaceObject, undo: Option<UndoState>) {
    record.properties.insert(
        "undo".to_owned(),
        undo.map_or(serde_json::Value::Null, |undo| {
            serde_json::Value::String(undo.as_str().to_owned())
        }),
    );
}

/// Where the undo folder of `run` says what waited for your answer in its
/// copy of `revision`.
fn undo_waits(run: &str, revision: &str) -> String {
    format!("{UNDO_FOLDER}/{run}/{revision}.waits")
}

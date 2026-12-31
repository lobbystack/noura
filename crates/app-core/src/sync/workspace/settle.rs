//! Bringing an object's file in line with its live set
//! (docs/workspace-format/sync-v2.md §16): one live state is written to
//! disk through `local-core`'s checked writes, unless the local file holds
//! edits sync hasn't captured yet, which it never overwrites. Two or more
//! live states are a conflict: the device whose file matches a branch or
//! holds local edits keeps its file, every other branch goes to the review
//! store under `.noura/sync/<device-id>/conflicts/`, and a device that holds
//! neither shows the branch with the lowest operation digest. Identical
//! branches aren't a conflict, a path-only change and a content-only
//! change merge, and an edit against a delete keeps the edit and asks.
//!
//! Two objects collide when their paths match after NFC normalization and
//! simple case folding, or when one path is a folder prefix of the other's.
//! The one whose current state operation has the higher digest yields: its
//! author's device moves it to the first free `name (n).ext`, and other
//! devices show it there without writing until the move arrives.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use local_core::SyncedExpect;
use sync_protocol::types::{Digest, Id};
use workspace_format::orb::RunStatus;

use super::state::{Content as Carried, Local, OpKey};
use super::{SyncError, WorkspaceSync, core, journal, same_state, stat};

pub(crate) use sync_protocol::matching::fold;
use sync_protocol::matching::{Placement, marker_folder, refuses_marker_path};

/// Largest managed Markdown file whose base bytes are stashed in the local
/// sync journal to enable offline three-way property merges (§16).
const MAX_BASE_BYTES: u64 = 256 * 1024;

/// Managed object types eligible for automatic property-by-property merge
/// (§16). Security-sensitive and protocol-fenced objects (`orb`, `orb-run`,
/// `chat`, `chat-message`, grants, approvals) keep their own settlement rules.
pub(super) fn is_mergeable_object_id(object_id: &str) -> bool {
    object_id.starts_with("task_") || object_id.starts_with("event_")
}

/// The bytes of a version sync holds while it applies a page: in memory, as
/// an inline payload carries them, or in a file outside the workspace, such
/// as a download in the journal's `downloads/` or a review store copy, which
/// sync streams so a large attachment never sits in memory. Every write
/// from a file checks the bytes against the version's revision as they
/// stream.
#[derive(Clone, Debug)]
pub(crate) enum Body {
    /// The bytes themselves.
    Bytes(Vec<u8>),
    /// A file whose bytes hashed to the version's revision.
    File(PathBuf),
}

/// The bodies of the files a page carried, by revision.
pub(crate) type Bodies = BTreeMap<Digest, Body>;

impl Body {
    /// The bytes, when they sit in memory.
    pub(crate) fn bytes(&self) -> Option<&[u8]> {
        match self {
            Body::Bytes(bytes) => Some(bytes),
            Body::File(_) => None,
        }
    }

    /// How many bytes it holds.
    pub(crate) fn len(&self) -> u64 {
        match self {
            Body::Bytes(bytes) => bytes.len() as u64,
            Body::File(path) => std::fs::metadata(path).map_or(0, |m| m.len()),
        }
    }
}

/// `path` as the file system names it: each component as its folder lists
/// it, which differs in case on a file system that ignores case. The
/// result stays a canonical sync path; the mapping to Windows aliases
/// happens at the filesystem boundary.
pub(crate) fn actual_path(engine: &local_core::WorkspaceEngine, path: &str) -> String {
    let mut folder = engine.root().to_owned();
    let mut parts = Vec::new();
    for component in path.split('/') {
        let local_component = engine.sync_local_path(component);
        let exact = folder.join(&local_component);
        let name = if std::fs::symlink_metadata(&exact).is_ok() {
            std::fs::read_dir(&folder)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|entry| entry.file_name().into_string().ok())
                .find(|name| name == &local_component)
                .or_else(|| {
                    std::fs::read_dir(&folder)
                        .into_iter()
                        .flatten()
                        .flatten()
                        .filter_map(|entry| entry.file_name().into_string().ok())
                        .find(|name| fold(name) == fold(&local_component))
                })
                .unwrap_or(local_component)
        } else {
            local_component
        };
        folder = folder.join(&name);
        parts.push(engine.sync_canonical_path(&name).unwrap_or(name));
    }
    parts.join("/")
}

/// Whether two paths collide (§16): equal once folded, or one a folder
/// prefix of the other.
pub(crate) fn collide(a: &str, b: &str) -> bool {
    let (a, b) = (fold(a), fold(b));
    a == b || b.starts_with(&format!("{a}/")) || a.starts_with(&format!("{b}/"))
}

/// The first free `name (n).ext`, with n counting up from 2, among
/// `taken` and the files on disk under `root`.
pub(crate) fn free_name(path: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let (folder, file) = match path.rsplit_once('/') {
        Some((folder, file)) => (Some(folder), file),
        None => (None, path),
    };
    let (stem, extension) = match file.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, Some(extension)),
        _ => (file, None),
    };
    for n in 2.. {
        let name = match extension {
            Some(extension) => format!("{stem} ({n}).{extension}"),
            None => format!("{stem} ({n})"),
        };
        let candidate = match folder {
            Some(folder) => format!("{folder}/{name}"),
            None => name,
        };
        if !taken(&candidate) {
            return candidate;
        }
    }
    unreachable!("some name is free")
}

/// Whether [`free_name`] may have made `aside` from `path`, or from another
/// name it made from it.
fn is_aside(aside: &str, path: &str) -> bool {
    std::iter::successors(own_name(aside), |name| own_name(name)).any(|name| name == path)
}

/// The path [`free_name`] would have made `aside` from, if any.
fn own_name(aside: &str) -> Option<String> {
    let start = aside.rfind('/').map_or(0, |slash| slash + 1);
    let end = match aside[start..].rfind('.') {
        Some(dot) if dot > 0 => start + dot,
        _ => aside.len(),
    };
    let (stem, digits) = aside[..end].strip_suffix(')')?.rsplit_once(" (")?;
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| format!("{stem}{}", &aside[end..]))
}

/// The run record `body` at `path` with a stop asked for, while its run is
/// live. Every device writes the same bytes, so the resolutions they sign
/// at once agree.
fn with_stop(path: &str, body: Body, revision: Digest) -> (Body, Digest) {
    let bytes = match &body {
        Body::Bytes(bytes) => bytes.clone(),
        Body::File(file) => match std::fs::read(file) {
            Ok(bytes) => bytes,
            Err(_) => return (body, revision),
        },
    };
    let workspace_format::ParsedMarkdown::Managed(mut object) =
        workspace_format::parse_markdown(path, &bytes)
    else {
        return (body, revision);
    };
    let live = workspace_format::orb::read_orb_run(&object)
        .is_ok_and(|run| matches!(run.status, RunStatus::Queued | RunStatus::Running));
    if !live {
        return (body, revision);
    }
    object
        .properties
        .insert("stop_requested".to_owned(), serde_json::Value::Bool(true));
    match workspace_format::orb::orb_registry().serialize_over(&bytes, &object) {
        Ok(stopped) => {
            let revision = sync_protocol::crypto::hash(&stopped);
            (Body::Bytes(stopped), revision)
        }
        Err(_) => (body, revision),
    }
}

/// Whether the object's file still is the state it was written from, and
/// `target` holds another one. Signing an edit moves the base along with
/// the file, so only a state that came from the server is ahead of it.
fn follows(object: &super::state::Object, target: OpKey) -> bool {
    let content = |key: &OpKey| object.states.get(key).and_then(|s| s.content.as_ref());
    let (Some(local), Some(base), Some(target)) = (
        object.local.as_ref(),
        object.base.as_ref().and_then(content),
        content(&target),
    ) else {
        return false;
    };
    !base.delete && base.revision == local.revision && !super::same_state(base, target)
}

#[cfg(feature = "test-hooks")]
thread_local! {
    /// What a test does between a write and its record in the journal.
    static AFTER_WRITE: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
    /// What a test does once a file moved out of another's way.
    static AFTER_ASIDE: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

impl WorkspaceSync {
    /// The `marker_rid` of each domain in the verified policy.
    fn marker_rids(&self) -> Vec<Id> {
        self.remote.as_ref().map_or_else(Vec::new, |r| {
            r.policy
                .head_snapshot()
                .domains
                .values()
                .filter_map(|d| d.marker_rid)
                .collect()
        })
    }

    /// Brings `rid`'s file in line with its live set. `contents` holds the
    /// bytes of the files the page carried, by revision.
    pub(super) fn settle(&mut self, rid: Id, contents: &Bodies) -> Result<(), SyncError> {
        let Some(object) = self.state.objects.get(&rid).cloned() else {
            return Ok(());
        };
        let branches = self.branches(&rid, &object);
        if branches.is_empty() {
            return Ok(());
        }
        if branches.len() > 1 && self.settle_run_record(&rid, &branches, contents)? {
            return Ok(());
        }
        // A held version stays in its file until you choose (§15), and an
        // edit that waits in the outbox until the server takes it, as a
        // conflict branch if it must be.
        let edited = self.holds_its_file(&rid) || self.unsent_edit(&rid, &object);
        // This page may be the one that brings this device's record back, as
        // when a download reads the log again: it settles once the page is
        // in.
        if self.awaits_echo(&object) {
            self.sending.sent.insert(rid);
        }
        if branches.len() == 1 {
            // A text-mode note's file follows its document (§22).
            let text = object
                .states
                .get(&branches[0].key)
                .and_then(|state| state.content.as_ref())
                .is_some_and(|content| content.text.is_some());
            if text {
                return Ok(());
            }
            let deleted = object
                .states
                .get(&branches[0].key)
                .and_then(|state| state.content.as_ref())
                .is_some_and(|content| content.delete);
            let edited = edited || (deleted && self.keep_typed_past(rid, branches[0].key)?);
            return self.adopt_state(rid, branches[0].key, edited, contents);
        }
        if let Some((path_branch, content_branch)) = self.disjoint(&rid, &branches) {
            return self.merge(rid, path_branch, content_branch, edited, contents);
        }
        if self.settle_managed_merge(rid, &branches, edited, contents)? {
            return Ok(());
        }
        let deletes: Vec<_> = branches.iter().filter(|b| b.path.is_none()).collect();
        let edit_against_delete = deletes.len() == 1 && branches.len() == 2;
        let on_disk = branches.iter().any(|b| b.on_disk && b.path.is_some());
        if !edited && !on_disk {
            // The device holds neither: it shows the lowest digest, or the
            // edit when the other branch deletes. A branch whose bytes it
            // can't build yet gives way to the next, and the conflict stands
            // either way.
            let first = if edit_against_delete {
                branches.iter().find(|b| b.path.is_some())
            } else {
                branches.first()
            };
            let order = first.into_iter().chain(&branches).map(|b| b.key);
            for key in order.collect::<Vec<_>>() {
                if self.can_show(&rid, &key, contents) {
                    self.adopt_state(rid, key, false, contents)?;
                    break;
                }
            }
        }
        for branch in &branches {
            self.keep_for_review(&rid, &branch.key, contents)?;
        }
        Ok(())
    }

    /// Whether `rid`'s file stays as it is whatever arrives: it holds edits
    /// sync hasn't captured, or a held version that waits for your choice.
    pub(super) fn holds_its_file(&self, rid: &Id) -> bool {
        self.local_edit(rid) || self.state.held.contains_key(rid)
    }

    /// Whether a state of `rid` this device signed still waits in the
    /// outbox, or the log hasn't brought it back since the server took it.
    /// A rewrite carries no edit.
    fn unsent_edit(&self, rid: &Id, object: &super::state::Object) -> bool {
        self.unsent_state(rid, object, |_| true) || self.awaits_echo(object)
    }

    /// Whether a `file` operation of `rid` this device signed still waits
    /// in the outbox. Its bytes are in no document, so the merged text
    /// doesn't hold them.
    pub(super) fn unsent_file_edit(&self, rid: &Id) -> bool {
        self.state.objects.get(rid).is_some_and(|object| {
            self.unsent_state(rid, object, |state| {
                state.content.as_ref().is_some_and(|c| c.text.is_none())
            })
        })
    }

    fn unsent_state(
        &self,
        rid: &Id,
        object: &super::state::Object,
        counts: impl Fn(&super::state::StateInfo) -> bool,
    ) -> bool {
        self.state.outbox.iter().any(|outgoing| {
            let record = &outgoing.record;
            record.body.rid == *rid
                && !outgoing.rewrite
                && object
                    .states
                    .get(&OpKey {
                        device: record.body.device,
                        counter: record.body.counter,
                    })
                    .is_some_and(&counts)
        })
    }

    /// Whether `rid`'s file holds edits sync hasn't captured: its bytes
    /// differ from the ones the journal last saw, or it went away, or a
    /// delete the server refused waits to go out again.
    pub(super) fn local_edit(&self, rid: &Id) -> bool {
        let object = self.state.objects.get(rid);
        if object.is_some_and(|o| o.delete_again) {
            return true;
        }
        let Some(local) = object.and_then(|o| o.local.as_ref()) else {
            return false;
        };
        match stat(&self.engine, &local.path) {
            // One that doesn't read now may hold anything.
            Err(_) | Ok(None) => true,
            Ok(Some((size, modified, file_id)))
                if size == local.size
                    && modified == local.modified_ns
                    && file_id == local.file_id =>
            {
                false
            }
            Ok(Some(_)) => match self.engine.hash_synced(&local.path) {
                Ok(Some(revision)) => revision != local.revision.to_hex(),
                _ => true,
            },
        }
    }

    /// When every branch is a valid `orb-run` record, keeps the version
    /// [`settle_runs`](workspace_format::orb::settle_runs) picks without
    /// asking: the highest lease epoch, and at one epoch the latest record
    /// of its one holder. Moves each other branch to review as a stale
    /// step. A stop in one of those, such as a phone's cancel that crossed
    /// a computer's claim, goes into the version kept while its run is
    /// live. Returns whether it resolved the conflict.
    fn settle_run_record(
        &mut self,
        rid: &Id,
        branches: &[super::Branch],
        contents: &Bodies,
    ) -> Result<bool, SyncError> {
        let mut runs = Vec::new();
        let mut found: Vec<(OpKey, String, Body, Digest)> = Vec::new();
        for branch in branches {
            let Some(path) = branch.path.as_deref() else {
                return Ok(false);
            };
            let Ok(body) = self.content_body(rid, &branch.key, contents) else {
                return Ok(false);
            };
            let bytes = match &body {
                Body::Bytes(bytes) => bytes.clone(),
                Body::File(file) => match std::fs::read(file) {
                    Ok(bytes) => bytes,
                    Err(_) => return Ok(false),
                },
            };
            let workspace_format::ParsedMarkdown::Managed(object) =
                workspace_format::parse_markdown(path, &bytes)
            else {
                return Ok(false);
            };
            if object.object_type != workspace_format::orb::ORB_RUN_TYPE {
                return Ok(false);
            }
            let Ok(run) = workspace_format::orb::read_orb_run(&object) else {
                return Ok(false);
            };
            let revision = self.state.objects[rid]
                .states
                .get(&branch.key)
                .and_then(|state| state.content.as_ref())
                .map(|content| content.revision)
                .unwrap_or_else(|| sync_protocol::crypto::hash(&bytes));
            runs.push(run);
            found.push((branch.key, path.to_owned(), body, revision));
        }
        // Two holders wrote the same epoch: the server misbehaved, and the
        // normal conflict path asks instead of guessing.
        let Some(settled) = workspace_format::orb::settle_runs(&runs) else {
            return Ok(false);
        };
        for (index, (key, ..)) in found.iter().enumerate() {
            if index != settled.keep {
                self.keep_for_review_copy(rid, key, contents, true)?;
            }
        }
        let (_, path, body, revision) = found.swap_remove(settled.keep);
        let (body, revision) = if settled.stop {
            with_stop(&path, body, revision)
        } else {
            (body, revision)
        };
        self.place(rid, &path, &body, revision)?;
        let found_on_disk = self.found_on_disk(&path)?;
        if found_on_disk.revision != revision {
            return Ok(false);
        }
        let view: BTreeSet<OpKey> = self.live_states(rid).into_iter().collect();
        let covers = self.covers_of(rid, &view);
        let domain = self.object_domain(rid);
        if let Some(cleared) = self.clear(Some(*rid), &found_on_disk, domain)? {
            self.sign_file(*rid, cleared, covers)?;
        }
        self.save()?;
        Ok(true)
    }

    /// Writes the state at `target` to disk when the file doesn't hold
    /// edits, else keeps it for review.
    fn adopt_state(
        &mut self,
        rid: Id,
        target: OpKey,
        edited: bool,
        contents: &Bodies,
    ) -> Result<(), SyncError> {
        let own = self.credentials.keys.device();
        let object = &self.state.objects[&rid];
        // This device's own state is on disk already, unless a lost
        // journal left the object with no file, as when the file went too,
        // or its own edits come back page by page, as when it downloads a
        // workspace it wrote in before.
        if object.base == Some(target)
            || (target.device == own && object.local.is_some() && !follows(object, target))
        {
            return Ok(());
        }
        let Some(content) = object.states.get(&target).and_then(|s| s.content.clone()) else {
            return Ok(());
        };
        // Only `delete_domain` retires a marker: a delete of one, or a move
        // off a marker path, keeps the file and the recorded root, and the
        // files beneath it wait (§9).
        if self.marker_objects().contains(&rid)
            && (content.delete || marker_folder(&content.path).is_none())
        {
            if !self.state.refused.contains(&rid) {
                self.state.refused.push(rid);
            }
            return self.keep_for_review(&rid, &target, contents);
        }
        // An object at a `.noura-domain` path that no domain names as its
        // marker would hold files after a sync without the journal: the
        // device writes none and lists it for review (§9).
        if !content.delete && refuses_marker_path(&rid, &content.path, &self.marker_rids()) {
            if !self.state.refused.contains(&rid) {
                self.state.refused.push(rid);
            }
            return self.keep_for_review(&rid, &target, contents);
        }
        if edited {
            return self.keep_for_review(&rid, &target, contents);
        }
        if content.delete {
            if let Some(local) = object.local.clone() {
                // A note that moved has its new file already.
                let moved = content.moved.filter(|to| self.goes_on_as(&rid, to));
                let moved = moved.and_then(|to| self.state.objects.get(&to));
                if let Some(to) = moved.and_then(|o| o.local.as_ref()) {
                    self.engine.goes_on_at(&local.path, &to.path);
                }
                match self
                    .engine
                    .delete_synced(&local.path, &local.revision.to_hex())
                {
                    Ok(()) => {}
                    Err(error) if error.code == "revision_conflict" => {
                        return self.keep_for_review(&rid, &target, contents);
                    }
                    Err(error) => return Err(core(error)),
                }
            }
            let author = self.author_account(&target.device);
            let object = self.state.objects.get_mut(&rid).expect("present");
            object.local = None;
            object.base = Some(target);
            object.author = author;
            self.authors_dirty = true;
            return Ok(());
        }
        self.hold_uncovered(&rid, &content.path);
        let synced = match self.placement_with_exception(&rid, &content.path) {
            Placement::At(path) | Placement::Shared(path) => path,
            // A path that left the object's root: the file stays, and the
            // change goes to review (§9).
            Placement::Outside(_) => return self.keep_for_review(&rid, &target, contents),
        };
        let (body, revision) = self.state_body(&rid, &target, contents)?;
        let (path, displaced) = self.destination(&rid, &target, &synced);
        for other in displaced {
            if let Err(error) = self.move_aside(&other) {
                tracing::warn!(%error, "a file that yields its path couldn't move aside");
                return self.keep_for_review(&rid, &target, contents);
            }
        }
        match self.place(&rid, &path, &body, revision) {
            Ok(()) => {
                if !content.object_id.is_empty() && body.len() <= MAX_BASE_BYTES {
                    self.keep_managed_base(&rid, &target, &body);
                }
                let author = self.author_account(&target.device);
                let object = self.state.objects.get_mut(&rid).expect("present");
                object.base = Some(target);
                object.author = author;
                self.authors_dirty = true;
                Ok(())
            }
            Err(SyncError::FileChanged) => self.keep_for_review(&rid, &target, contents),
            Err(error) => Err(error),
        }
    }

    /// The bytes the file takes for the state at `key`, with their
    /// revision: a text-mode state's come from the note's document, which
    /// its record alone doesn't hold (§22).
    pub(super) fn state_body(
        &mut self,
        rid: &Id,
        key: &OpKey,
        contents: &Bodies,
    ) -> Result<(Body, Digest), SyncError> {
        let content = self.state.objects[rid]
            .states
            .get(key)
            .and_then(|s| s.content.clone())
            .ok_or_else(|| SyncError::Invalid("that version didn't open".into()))?;
        if content.text.is_some()
            && let Some(bytes) = self.text_body_of(rid)?
        {
            let revision = sync_protocol::crypto::hash(&bytes);
            return Ok((Body::Bytes(bytes), revision));
        }
        Ok((self.content_body(rid, key, contents)?, content.revision))
    }

    /// Whether the device can write the file of the state at `key`.
    fn can_show(&mut self, rid: &Id, key: &OpKey, contents: &Bodies) -> bool {
        let deletes = self.state.objects[rid]
            .states
            .get(key)
            .and_then(|s| s.content.as_ref())
            .is_some_and(|content| content.delete);
        deletes || self.state_body(rid, key, contents).is_ok()
    }

    /// Puts `body`, whose bytes hash to `revision`, at `path` as `rid`'s
    /// file: moves its current file there when it has one, writes the bytes
    /// when they differ, and records the file in the journal. A file that
    /// changed since the journal saw it, or another file at `path`, fails
    /// with `revision_conflict`.
    pub(super) fn place(
        &mut self,
        rid: &Id,
        path: &str,
        body: &Body,
        revision: Digest,
    ) -> Result<(), SyncError> {
        let local = self.state.objects.get(rid).and_then(|o| o.local.clone());
        let write = |expected: &SyncedExpect| {
            match body {
                Body::Bytes(bytes) => self.engine.write_synced(path, bytes, expected),
                Body::File(source) => {
                    self.engine
                        .write_synced_from(path, source, &revision.to_hex(), expected)
                }
            }
            .map_err(Box::new)
        };
        match local {
            Some(local) => {
                if local.path != path {
                    self.engine
                        .move_synced(&local.path, path, &local.revision.to_hex())
                        .map_err(core)?;
                }
                if local.revision != revision {
                    write(&SyncedExpect::Revision(local.revision.to_hex()))
                        .map_err(|error| core(*error))?;
                }
            }
            None => match write(&SyncedExpect::Absent) {
                Ok(()) => {}
                Err(error) if error.code == "revision_conflict" => {
                    // Already there, as after a restart mid-page.
                    let there = self.engine.hash_synced(path).ok().flatten();
                    if there != Some(revision.to_hex()) {
                        return Err(core(*error));
                    }
                }
                Err(error) => return Err(core(*error)),
            },
        }
        #[cfg(feature = "test-hooks")]
        if let Some(hook) = AFTER_WRITE.take() {
            hook();
        }
        // A folder that differs only in case on a file system that ignores
        // case keeps its own name: the journal records the file where the
        // walk will find it.
        let path = actual_path(&self.engine, path);
        self.stands_at(rid, path, revision)
    }

    /// Runs `hook` once, on this thread, right after the next file sync
    /// writes and before the journal records it.
    #[cfg(feature = "test-hooks")]
    pub fn after_next_write(hook: impl FnOnce() + 'static) {
        AFTER_WRITE.set(Some(Box::new(hook)));
    }

    /// Runs `hook` once, on this thread, right after the next file moves out
    /// of another's way.
    #[cfg(feature = "test-hooks")]
    pub fn after_next_aside(hook: impl FnOnce() + 'static) {
        AFTER_ASIDE.set(Some(Box::new(hook)));
    }

    /// The bytes of the state at `key`: from the page, the review store, or
    /// a file on disk that holds them, its own or another object's, which
    /// it hashes again first.
    pub(super) fn content_body(
        &self,
        rid: &Id,
        key: &OpKey,
        contents: &Bodies,
    ) -> Result<Body, SyncError> {
        let object = &self.state.objects[rid];
        let content = object
            .states
            .get(key)
            .and_then(|s| s.content.as_ref())
            .ok_or_else(|| SyncError::Invalid("that version didn't open".into()))?;
        if let Some(body) = contents.get(&content.revision) {
            return Ok(body.clone());
        }
        if let Some(kept) = &content.kept
            && let Ok(path) = self.journal.kept_path(kept, &content.revision)
        {
            return Ok(Body::File(path));
        }
        let own = object.local.iter();
        let others = self
            .state
            .objects
            .iter()
            .filter(|(other, _)| *other != rid)
            .filter_map(|(_, o)| o.local.as_ref());
        for local in own.chain(others) {
            if local.revision == content.revision
                && self.engine.hash_synced(&local.path).ok().flatten()
                    == Some(content.revision.to_hex())
            {
                return Ok(Body::File(self.engine.sync_local_join(&local.path)));
            }
        }
        Err(SyncError::Invalid(
            "the bytes of that version are gone".into(),
        ))
    }

    /// Keeps the bytes of the state at `key` in the review store, unless
    /// the file on disk holds them or the store already does.
    fn keep_for_review(
        &mut self,
        rid: &Id,
        key: &OpKey,
        contents: &Bodies,
    ) -> Result<(), SyncError> {
        self.keep_for_review_copy(rid, key, contents, false)
    }

    /// [`Self::keep_for_review`], keeping a copy even when the file on disk
    /// holds the version, as before the higher epoch replaces it.
    fn keep_for_review_copy(
        &mut self,
        rid: &Id,
        key: &OpKey,
        contents: &Bodies,
        force: bool,
    ) -> Result<(), SyncError> {
        let object = &self.state.objects[rid];
        let Some(content) = object.states.get(key).and_then(|s| s.content.clone()) else {
            return Ok(());
        };
        if content.delete || content.kept.is_some() {
            return Ok(());
        }
        let on_disk = object
            .local
            .as_ref()
            .is_some_and(|l| l.path == content.path && l.revision == content.revision);
        if on_disk && !force {
            return Ok(());
        }
        let Ok(body) = self.content_body(rid, key, contents) else {
            return Ok(());
        };
        let digest = object.states[key].digest;
        let relative = format!(
            "{}/{}/{}",
            journal::CONFLICTS,
            rid.to_hex(),
            digest.to_hex()
        );
        match &body {
            Body::Bytes(bytes) => self.journal.keep(&relative, bytes)?,
            Body::File(source) => self
                .journal
                .keep_file(&relative, source, &content.revision)?,
        }
        if let Some(content) = self
            .state
            .objects
            .get_mut(rid)
            .and_then(|o| o.states.get_mut(key))
            .and_then(|s| s.content.as_mut())
        {
            content.kept = Some(relative);
        }
        Ok(())
    }

    /// Stashes a small `task` or `event` Markdown file's bytes in the local
    /// journal so a future offline divergence from this base can run three-way
    /// property merge (§16) without fetching the base blob. Kept outside
    /// `content.kept` so the review store (`conflicts/`) and archive logic stay
    /// untouched.
    pub(super) fn keep_managed_base(&mut self, rid: &Id, key: &OpKey, body: &Body) {
        let Some(state) = self.state.objects.get(rid).and_then(|o| o.states.get(key)) else {
            return;
        };
        let Some(content) = state.content.as_ref() else {
            return;
        };
        if content.delete || !is_mergeable_object_id(&content.object_id) {
            return;
        }
        let relative = format!("bases/{}/{}", rid.to_hex(), state.digest.to_hex());
        if self.journal.kept(&relative, &content.revision).is_ok() {
            return;
        }
        let _ = match body {
            Body::Bytes(bytes) => self.journal.keep(&relative, bytes),
            Body::File(source) => self.journal.keep_file(&relative, source, &content.revision),
        };
    }

    /// Reads the bytes of a state for managed-object merge, falling back to the
    /// stashed `bases/` copy when the bytes are neither in `contents`, in the
    /// review store, nor on disk.
    fn managed_state_bytes(&self, rid: &Id, key: &OpKey, contents: &Bodies) -> Option<Vec<u8>> {
        if let Ok(body) = self.content_body(rid, key, contents) {
            return match body {
                Body::Bytes(bytes) => Some(bytes),
                Body::File(path) => std::fs::read(path).ok(),
            };
        }
        let state = self.state.objects.get(rid)?.states.get(key)?;
        let content = state.content.as_ref()?;
        let relative = format!("bases/{}/{}", rid.to_hex(), state.digest.to_hex());
        self.journal.kept(&relative, &content.revision).ok()
    }

    /// Three-way property merge for two live branches of a managed Markdown
    /// object sharing a common base (§16), such as a repeating task completed
    /// offline on two devices. Serializes over the common base bytes so every
    /// device produces identical bytes. Returns whether it resolved the conflict.
    fn settle_managed_merge(
        &mut self,
        rid: Id,
        branches: &[super::Branch],
        edited: bool,
        contents: &Bodies,
    ) -> Result<bool, SyncError> {
        if edited {
            return Ok(false);
        }
        let [a, b] = branches else {
            return Ok(false);
        };
        let (Some(ca), Some(cb)) = (
            self.state.objects[&rid]
                .states
                .get(&a.key)
                .and_then(|s| s.content.clone()),
            self.state.objects[&rid]
                .states
                .get(&b.key)
                .and_then(|s| s.content.clone()),
        ) else {
            return Ok(false);
        };
        if ca.delete
            || cb.delete
            || ca.text.is_some()
            || cb.text.is_some()
            || !is_mergeable_object_id(&ca.object_id)
            || !is_mergeable_object_id(&cb.object_id)
        {
            return Ok(false);
        }
        let Some(base_key) = self.base_of(&rid, &a.key) else {
            return Ok(false);
        };
        if self.base_of(&rid, &b.key) != Some(base_key) {
            return Ok(false);
        }
        let Some(cbase) = self.state.objects[&rid]
            .states
            .get(&base_key)
            .and_then(|s| s.content.clone())
        else {
            return Ok(false);
        };
        if cbase.delete || cbase.object_id.is_empty() {
            return Ok(false);
        }
        let (Some(base_bytes), Some(a_bytes), Some(b_bytes)) = (
            self.managed_state_bytes(&rid, &base_key, contents),
            self.managed_state_bytes(&rid, &a.key, contents),
            self.managed_state_bytes(&rid, &b.key, contents),
        ) else {
            return Ok(false);
        };
        let (
            workspace_format::ParsedMarkdown::Managed(base_obj),
            workspace_format::ParsedMarkdown::Managed(a_obj),
            workspace_format::ParsedMarkdown::Managed(b_obj),
        ) = (
            workspace_format::parse_markdown(&cbase.path, &base_bytes),
            workspace_format::parse_markdown(&ca.path, &a_bytes),
            workspace_format::parse_markdown(&cb.path, &b_bytes),
        )
        else {
            return Ok(false);
        };
        if !matches!(base_obj.object_type.as_str(), "task" | "event") {
            return Ok(false);
        }
        let Some(merged) = workspace_format::merge_object::merge_objects(&base_obj, &a_obj, &b_obj)
        else {
            return Ok(false);
        };
        let Ok(merged_bytes) =
            workspace_format::ObjectTypeRegistry::new().serialize_over(&base_bytes, &merged)
        else {
            return Ok(false);
        };
        let revision = sync_protocol::crypto::hash(&merged_bytes);
        let path = merged.relative_path.clone();
        let body = Body::Bytes(merged_bytes);
        match self.place(&rid, &path, &body, revision) {
            Ok(()) => {}
            Err(SyncError::FileChanged) => return Ok(false),
            Err(error) => return Err(error),
        }
        let device = self.credentials.keys.device();
        let writes = self.remote.as_ref().is_some_and(|r| {
            r.policy
                .head_snapshot()
                .can_write(&device, &self.state.domain)
        });
        if writes && self.stopped.is_none() {
            let view = BTreeSet::from([a.key, b.key]);
            let covers = self.covers_of(&rid, &view);
            let found = self.found_on_disk(&path)?;
            if found.revision != revision {
                return Ok(false);
            }
            let domain = self.object_domain(&rid);
            if let Some(cleared) = self.clear(Some(rid), &found, domain)? {
                self.sign_file(rid, cleared, covers)?;
            }
        } else {
            let author = self.author_account(&a.key.device);
            let object = self.state.objects.get_mut(&rid).expect("present");
            object.base = Some(a.key);
            object.author = author;
            self.authors_dirty = true;
        }
        Ok(true)
    }

    /// Two branches that changed only the path and only the content,
    /// relative to the one base operation their covers name (§16): the
    /// path branch first.
    fn disjoint(&self, rid: &Id, branches: &[super::Branch]) -> Option<(OpKey, OpKey)> {
        let [a, b] = branches else {
            return None;
        };
        let object = &self.state.objects[rid];
        let content = |key: &OpKey| object.states.get(key).and_then(|s| s.content.clone());
        let (ca, cb) = (content(&a.key)?, content(&b.key)?);
        if ca.delete || cb.delete {
            return None;
        }
        let base = self.base_of(rid, &a.key)?;
        if self.base_of(rid, &b.key)? != base {
            return None;
        }
        let cbase = content(&base)?;
        if cbase.delete {
            return None;
        }
        let path_only = |c: &Carried| c.path != cbase.path && c.revision == cbase.revision;
        let content_only = |c: &Carried| c.path == cbase.path && c.revision != cbase.revision;
        if path_only(&ca) && content_only(&cb) {
            Some((a.key, b.key))
        } else if path_only(&cb) && content_only(&ca) {
            Some((b.key, a.key))
        } else {
            None
        }
    }

    /// The state operation `key` started from: the latest one in the
    /// journal that its covers name.
    pub(super) fn base_of(&self, rid: &Id, key: &OpKey) -> Option<OpKey> {
        let object = self.state.objects.get(rid)?;
        let covers = &object.states.get(key)?.covers;
        object
            .states
            .iter()
            .filter(|(other, _)| *other != key)
            .filter(|(other, _)| {
                covers
                    .iter()
                    .any(|c| c.device == other.device && other.counter <= c.counter)
            })
            // A record of this device on its way has no sequence yet and
            // comes after what the log holds.
            .max_by_key(|(_, info)| info.seq.unwrap_or(u64::MAX))
            .map(|(other, _)| *other)
    }

    /// Materializes the merge of a path-only and a content-only branch,
    /// and, on a device that may write the domain, signs the merge
    /// operation that covers both (§16).
    fn merge(
        &mut self,
        rid: Id,
        path_branch: OpKey,
        content_branch: OpKey,
        edited: bool,
        contents: &Bodies,
    ) -> Result<(), SyncError> {
        if edited {
            self.keep_for_review(&rid, &path_branch, contents)?;
            return self.keep_for_review(&rid, &content_branch, contents);
        }
        let object = &self.state.objects[&rid];
        let path = object.states[&path_branch]
            .content
            .as_ref()
            .map(|c| c.path.clone())
            .expect("a file");
        let revision = object.states[&content_branch]
            .content
            .as_ref()
            .map(|c| c.revision)
            .expect("a file");
        let body = self.content_body(&rid, &content_branch, contents)?;
        match self.place(&rid, &path, &body, revision) {
            Ok(()) => {}
            Err(SyncError::FileChanged) => {
                self.keep_for_review(&rid, &path_branch, contents)?;
                return self.keep_for_review(&rid, &content_branch, contents);
            }
            Err(error) => return Err(error),
        }
        let device = self.credentials.keys.device();
        let writes = self.remote.as_ref().is_some_and(|r| {
            r.policy
                .head_snapshot()
                .can_write(&device, &self.state.domain)
        });
        if writes && self.stopped.is_none() {
            let view = BTreeSet::from([path_branch, content_branch]);
            let covers = self.covers_of(&rid, &view);
            let found = self.found_on_disk(&path)?;
            // The file changed since: both versions wait for you.
            if found.revision != revision {
                self.keep_for_review(&rid, &path_branch, contents)?;
                return self.keep_for_review(&rid, &content_branch, contents);
            }
            let domain = self.object_domain(&rid);
            if let Some(cleared) = self.clear(Some(rid), &found, domain)? {
                self.sign_file(rid, cleared, covers)?;
            }
        } else {
            let author = self.author_account(&content_branch.device);
            let object = self.state.objects.get_mut(&rid).expect("present");
            object.base = Some(content_branch);
            object.author = author;
            self.authors_dirty = true;
        }
        Ok(())
    }

    /// Where `rid`'s state at `key` goes on this device: its path, or,
    /// when it collides with another object's and yields, the first free
    /// `name (n).ext`. The yielding object's author moves it with an
    /// operation in its next round; other devices only show it there (§16).
    /// Also returns the objects at colliding paths that yield to this one,
    /// which move aside first.
    pub(super) fn destination(&self, rid: &Id, key: &OpKey, path: &str) -> (String, Vec<Id>) {
        let digest = self.state.objects[rid].states[key].digest;
        let others = self.current_paths(rid);
        let colliding: Vec<&(Id, String, Digest)> = others
            .iter()
            .filter(|(_, other, _)| collide(path, other))
            .collect();
        // An object of a restricted domain outranks a workspace-domain
        // object that only waits for its move into that root (§9).
        let restricted = self.state.objects[rid].domain.is_some();
        let yields = colliding.iter().any(|(other, _, current)| {
            digest > *current && !(restricted && self.awaits_move(other))
        });
        if yields {
            return (self.free_for(rid, path), Vec::new());
        }
        let displaced = colliding.iter().map(|(other, _, _)| *other).collect();
        (path.to_owned(), displaced)
    }

    /// The other objects' local paths with the digests of their current
    /// state operations.
    fn current_paths(&self, rid: &Id) -> Vec<(Id, String, Digest)> {
        self.state
            .objects
            .iter()
            .filter(|(other, _)| *other != rid)
            .filter_map(|(other, o)| {
                let local = o.local.as_ref()?;
                let current = o.base.and_then(|b| o.states.get(&b)).map(|s| s.digest)?;
                Some((*other, local.path.clone(), current))
            })
            .collect()
    }

    /// The first free `name (n).ext` for `rid` at `path`.
    fn free_for(&self, rid: &Id, path: &str) -> String {
        let engine = &self.engine;
        let others = self.current_paths(rid);
        let taken = |candidate: &str| {
            others.iter().any(|(_, other, _)| collide(candidate, other))
                || engine.sync_local_join(candidate).exists()
        };
        free_name(path, &taken)
    }

    /// Moves `rid`'s file aside to the first free name, as an object that
    /// yields its path does; when this device wrote its current state, it
    /// signs the move in its next capture (§16).
    pub(super) fn move_aside(&mut self, rid: &Id) -> Result<(), SyncError> {
        let Some(local) = self.state.objects.get(rid).and_then(|o| o.local.clone()) else {
            return Ok(());
        };
        // An object that only waits for its move leaves the root (§9).
        if self.awaits_move(rid)
            && let Placement::Shared(path) = self.placement_of(rid, &local.path)
        {
            return self.relocate(rid, &path);
        }
        let free = self.free_for(rid, &local.path);
        self.relocate(rid, &free)
    }

    /// Moves `rid`'s file to `path`, or to the first free name beside it
    /// when something holds `path`. The object's synced path stays.
    pub(super) fn relocate(&mut self, rid: &Id, path: &str) -> Result<(), SyncError> {
        let Some(local) = self.state.objects.get(rid).and_then(|o| o.local.clone()) else {
            return Ok(());
        };
        let taken = self
            .current_paths(rid)
            .iter()
            .any(|(_, other, _)| collide(path, other))
            || self.engine.sync_local_join(path).exists();
        let free = if taken {
            self.free_for(rid, path)
        } else {
            path.to_owned()
        };
        self.engine
            .move_synced(&local.path, &free, &local.revision.to_hex())
            .map_err(core)?;
        #[cfg(feature = "test-hooks")]
        if let Some(hook) = AFTER_ASIDE.take() {
            hook();
        }
        let free = actual_path(&self.engine, &free);
        self.stands_at(rid, free, local.revision)
    }

    /// Records that sync put `rid`'s file at `path` with the bytes of
    /// `revision`. Another app may already have written it again, so the
    /// size and time of the file count only once its bytes match; else the
    /// next capture reads it and finds the edit.
    fn stands_at(&mut self, rid: &Id, path: String, revision: Digest) -> Result<(), SyncError> {
        let there = stat(&self.engine, &path);
        // Someone moved or deleted a file sync knew right after sync wrote
        // it. The next walk finds a moved one by its bytes, so the journal
        // takes the ones written last. The round still ends here, so a
        // delete doesn't count as one that saw them.
        if matches!(there, Ok(None))
            && let Some(object) = self.state.objects.get_mut(rid)
            && let Some(local) = object.local.as_mut()
        {
            *local = Local {
                path: path.clone(),
                revision,
                size: u64::MAX,
                modified_ns: 0,
                file_id: None,
            };
            self.finding.walk_again();
        }
        let (size, modified_ns, file_id) = there
            .ok()
            .flatten()
            .ok_or_else(|| SyncError::Invalid("the written file went away".into()))?;
        let mut now = Local {
            path,
            revision,
            size,
            modified_ns,
            file_id,
        };
        let object = self.state.objects.get_mut(rid).expect("present");
        if object.local.as_ref() != Some(&now) {
            let there = self.engine.hash_synced(&now.path).ok().flatten();
            if there != Some(revision.to_hex()) {
                // No file has this size, so no walk takes it as unchanged.
                now.size = u64::MAX;
            }
            object.local = Some(now);
        }
        Ok(())
    }

    /// Objects whose live state this device yields to another object's
    /// path and wrote itself: it moves each to the name it shows, with an
    /// ordinary operation, in its next capture (§16).
    pub(super) fn yielded_moves(&self) -> Vec<Id> {
        let own = self.credentials.keys.device();
        self.state
            .objects
            .iter()
            .filter(|(rid, _)| !self.is_left_copy(rid))
            .filter_map(|(rid, object)| {
                let base = object.base?;
                let local = object.local.as_ref()?;
                let content = object.states.get(&base)?.content.as_ref()?;
                let shown = match self.placement_with_exception(rid, &content.path) {
                    Placement::At(path) | Placement::Shared(path) => path,
                    Placement::Outside(_) => return None,
                };
                (base.device == own && !content.delete && fold(&shown) != fold(&local.path))
                    .then_some(*rid)
            })
            .collect()
    }

    /// Files that another device's object shows at `name (n).ext` although
    /// nothing has its own name any more, as when the file that had it left
    /// later on: each with the path it belongs at (§16).
    fn shown_aside(&self) -> Vec<(Id, String)> {
        let own = self.credentials.keys.device();
        let objects = self.state.objects.iter();
        objects
            .filter_map(|(rid, object)| {
                let base = object.base.filter(|base| base.device != own)?;
                let local = object.local.as_ref()?;
                own_name(&local.path)?;
                let content = object.states.get(&base)?.content.as_ref()?;
                if content.delete {
                    return None;
                }
                // A text-mode note's document says where it goes.
                let path = match content.text {
                    Some(_) => self.note_path(rid)?,
                    None => content.path.clone(),
                };
                let shown = match self.placement_of(rid, &path) {
                    Placement::At(path) | Placement::Shared(path) => path,
                    Placement::Outside(_) => return None,
                };
                (is_aside(&local.path, &shown)
                    && !self.holds_its_file(rid)
                    && !self.state.crossing.contains_key(rid)
                    && !self.is_left_copy(rid))
                .then_some((*rid, shown))
            })
            .collect()
    }

    /// Moves each file that no longer has to stand aside to its own name.
    pub(super) fn end_asides(&mut self) {
        for (rid, path) in self.shown_aside() {
            let others = self.current_paths(&rid);
            if others.iter().any(|(_, other, _)| collide(&path, other))
                || self.engine.sync_local_join(&path).exists()
            {
                continue;
            }
            if let Err(error) = self.relocate(&rid, &path) {
                tracing::warn!(%error, "a file keeps the name it got beside another");
            }
        }
    }

    /// Objects with a readable live state that this device hasn't written
    /// yet, such as one whose path another file held: it tries them again.
    /// What this device wrote last counts as soon as the server took it,
    /// before the log brings it back: another domain's page can come first.
    pub(super) fn unsettled(&self) -> Vec<Id> {
        self.state
            .objects
            .iter()
            .filter_map(|(rid, object)| {
                let live = self.live_states(rid);
                let [single] = live.as_slice() else {
                    return None;
                };
                let content = object.states.get(single)?.content.as_ref()?;
                let written = object
                    .base
                    .filter(|base| base.device == self.credentials.keys.device())
                    .and_then(|base| object.states.get(&base));
                #[cfg(feature = "test-hooks")]
                let written = written.filter(|state| !self.leaves_copies || state.seq.is_none());
                let cursor = self.log_of(object.domain).cursor;
                if written.is_some_and(|state| state.seq.is_none_or(|seq| seq > cursor)) {
                    return None;
                }
                let behind = object.base != Some(*single)
                    && object.local.is_none()
                    && !content.delete
                    && !object
                        .base
                        .and_then(|b| object.states.get(&b))
                        .and_then(|s| s.content.as_ref())
                        .is_some_and(|c| same_state(c, content));
                behind.then_some(*rid)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_collide_after_folding_or_as_a_folder_prefix() {
        assert!(collide("Notes/Plan.md", "notes/plan.md"));
        assert!(collide("Notes/Été.md", "Notes/E\u{301}te\u{301}.md"));
        assert!(collide("Notes/ÉTÉ.md", "Notes/été.md"));
        assert!(collide("Projects", "Projects/Plan.md"));
        assert!(!collide("Projects", "Projects2/Plan.md"));
        assert!(!collide("Plan.md", "Plan 2.md"));
    }

    #[test]
    fn the_first_free_name_counts_up_from_two() {
        let taken = |p: &str| ["Notes/Plan (2).md"].contains(&p);
        assert_eq!(free_name("Notes/Plan.md", &taken), "Notes/Plan (3).md");
        for path in ["Notes/Plan.md", "README", ".hidden", "a.b/c", "Plan (2).md"] {
            let aside = free_name(path, &|_| false);
            assert!(is_aside(&aside, path), "{path}");
            assert!(is_aside(&free_name(&aside, &|_| false), path), "{path}");
        }
        for path in ["Notes/Plan.md", "Plan (a).md", "Plan ().md", "a (2)/b.md"] {
            assert_eq!(own_name(path), None, "{path}");
            assert!(!is_aside(path, path), "{path}");
        }
        assert_eq!(free_name("README", &|_| false), "README (2)");
        assert_eq!(free_name(".hidden", &|_| false), ".hidden (2)");
    }
}

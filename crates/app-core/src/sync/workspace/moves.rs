//! Moves between key domains (docs/workspace-format/sync-v2.md §9): a file
//! that crosses a root boundary gets a new `rid` in the target domain,
//! whose state operation names the source in `origin`, and a reason-2
//! delete in the source, which names the target. The two records go in one
//! push, so each file sits in exactly one domain throughout. A device never
//! moves a file to a wider audience on its own: such a move waits for you
//! with the number of people who would newly see the file.

use std::collections::{BTreeMap, BTreeSet};

use sync_protocol::codec::{Decode, Encode};
use sync_protocol::matching::{Placement, RecordedRoot, beneath, domain_of};
use sync_protocol::messages::{MAX_BODY, PushFailureDetail, RecordRef};
use sync_protocol::records::{DeleteReason, Operation, Origin, Signed};
use sync_protocol::types::{Digest, Id};

use super::super::{Pushed, SyncError, SyncService, random};
use super::capture::Found;
use super::cleared::{Cleared, Move};
use super::gains::Shown;
use super::settle::collide;
use super::state::{Local, MovePair, Object};
use super::unread::Gone;
use super::{Body, PUSH_MARGIN, WorkspaceSync, core, hash, unix_now};

/// A file that left a restricted folder or would reach more people, which
/// waits until you confirm the move (§9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveReview {
    /// The object.
    pub rid: Id,
    /// Where the file sits now.
    pub path: String,
    /// The target domain, `None` for the workspace domain.
    pub target: Option<Id>,
    /// How many people who can't read the file now would read it there, or 0
    /// before this device knows the members.
    pub people: usize,
    /// What the question says, which your answer covers.
    pub shown: Shown,
}

/// A file under a held root, with what confirming it would show (§9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldFile {
    /// Where the file sits.
    pub path: String,
    /// The held folder.
    pub folder: String,
    /// How many people who can't read it now would read it in the domain
    /// it would otherwise go to.
    pub people: usize,
    /// Those people.
    pub readers: BTreeSet<Id>,
}

/// `local` as a file the next capture reads again.
pub(super) fn unread(local: Local) -> Local {
    Local {
        revision: Digest::ZERO,
        size: u64::MAX,
        ..local
    }
}

/// How long a manager's device leaves the device that restricted a folder
/// to finish its moves, before it moves the rest itself (§9).
pub const MOVE_WAIT: std::time::Duration = std::time::Duration::from_secs(600);

impl WorkspaceSync {
    /// The workspace domain's ID, wherever the device works.
    pub(super) fn workspace_domain(&self) -> Id {
        match self.active {
            Some(active) => self.state.restricted[&active].domain,
            None => self.state.domain,
        }
    }

    pub(super) fn domain_id(&self, domain: Option<Id>) -> Id {
        domain.unwrap_or_else(|| self.workspace_domain())
    }

    /// The accounts that read `domain`, at the accepted policy. A deleted
    /// domain's readers are the ones its last policy entry named.
    pub(super) fn reading_accounts(&self, domain: Option<Id>) -> BTreeSet<Id> {
        let id = self.domain_id(domain);
        self.remote.as_ref().map_or_else(BTreeSet::new, |remote| {
            let head = remote.policy.head_snapshot();
            let snapshot = (1..=head.revision)
                .rev()
                .filter_map(|revision| remote.policy.at(revision))
                .find(|snapshot| snapshot.domains.contains_key(&id))
                .unwrap_or(head);
            snapshot
                .readers(&id)
                .iter()
                .filter_map(|device| snapshot.account_of(device))
                .collect()
        })
    }

    /// Everyone who reads `to` and doesn't read `from`.
    pub(super) fn people_gained(&self, from: Option<Id>, to: Option<Id>) -> BTreeSet<Id> {
        let before = self.reading_accounts(from);
        let mut people = self.reading_accounts(to);
        people.retain(|person| !before.contains(person));
        people
    }

    /// Whether someone could read a file in `to` who can't in `from`. Before
    /// the device knows the members, any way out of a restricted domain
    /// counts.
    pub(super) fn reaches_more(&self, from: Option<Id>, to: Option<Id>) -> bool {
        #[cfg(feature = "test-hooks")]
        if self.leaves_copies {
            return false;
        }
        from != to
            && match self.remote {
                Some(_) => !self.people_gained(from, to).is_empty(),
                None => from.is_some(),
            }
    }

    /// Whether this device writes both domains of a move.
    pub(super) fn may_move(&self, from: Option<Id>, to: Option<Id>) -> bool {
        let device = self.credentials.keys.device();
        let (from, to) = (self.domain_id(from), self.domain_id(to));
        self.remote.as_ref().is_some_and(|remote| {
            let snapshot = remote.policy.head_snapshot();
            snapshot.can_write(&device, &from) && snapshot.can_write(&device, &to)
        })
    }

    /// Whether the object's latest state operation predates `root`'s
    /// `create_domain`: by position in the workspace domain's log, or, on a
    /// device that bootstrapped past that entry, by the policy revision the
    /// operation was signed at. Anything else is a later write, which a
    /// root never takes in (§9).
    fn sits_before(&self, object: &Object, root: &RecordedRoot) -> bool {
        let Some(created) = self.created_revision(&root.domain) else {
            return false;
        };
        let Some((seq, latest)) = object
            .states
            .values()
            .filter_map(|state| state.seq.map(|seq| (seq, state)))
            .max_by_key(|(seq, _)| *seq)
        else {
            return false;
        };
        match self.log_of(None).domain_entries.get(&created) {
            Some(entry) => seq < *entry,
            None => latest.policy_revision < created,
        }
    }

    /// The root whose files `path` lies among, when it belongs to a
    /// workspace-domain object that stays there until its move arrives
    /// (§9).
    pub(super) fn awaiting_root(&self, rid: &Id, path: &str) -> Option<&RecordedRoot> {
        let object = self.state.objects.get(rid)?;
        if object.domain.is_some() {
            return None;
        }
        self.state
            .roots
            .iter()
            .find(|root| beneath(path, &root.folder) && self.sits_before(object, root))
    }

    /// Where a workspace-domain object that predates a root sits: at its
    /// path, which the §9 exception keeps until its move lands.
    pub(super) fn stays_for_move(&self, rid: &Id, path: &str) -> bool {
        self.awaiting_root(rid, path).is_some()
    }

    /// Whether this device never pulled `domain`'s `create_domain` entry,
    /// because it bootstrapped past it.
    #[doc(hidden)]
    pub fn bootstrapped_past(&self, domain: &Id) -> bool {
        self.created_revision(domain)
            .is_some_and(|revision| !self.log_of(None).domain_entries.contains_key(&revision))
    }

    /// Whether `rid` waits for its move into the root that now holds it,
    /// so a grantee's edits to it wait too (§9).
    pub(super) fn awaits_move(&self, rid: &Id) -> bool {
        self.synced_path_of(rid)
            .is_some_and(|path| self.stays_for_move(rid, &path))
    }

    pub(super) fn synced_path_of(&self, rid: &Id) -> Option<String> {
        let object = self.state.objects.get(rid)?;
        object
            .states
            .values()
            .filter(|state| state.seq.is_some() || object.base.is_some())
            .max_by_key(|state| state.seq.unwrap_or(u64::MAX))
            .and_then(|state| state.content.as_ref())
            .filter(|content| !content.delete)
            .map(|content| content.path.clone())
    }

    /// Signs both halves of `rid`'s move to `target` into their domains'
    /// outboxes: the new object's state, with a new `rid` that names the
    /// source in `origin`, and a reason-2 delete of the source that names
    /// the new `rid`. An attachment gets a new blob under a new key, since
    /// the new `rid` has none to lend (§9).
    pub(super) fn sign_move(
        &mut self,
        rid: Id,
        cleared: Cleared,
        target: Option<Id>,
    ) -> Result<Id, SyncError> {
        let found = cleared.found();
        let source = self.object_domain(&rid);
        let new_rid = random(Id::random())?;
        let pair = MovePair {
            source: rid,
            target: new_rid,
        };
        let origin = Origin {
            domain: self.domain_id(source),
            rid,
        };
        let moved_to = Origin {
            domain: self.domain_id(target),
            rid: new_rid,
        };
        self.state.objects.insert(
            new_rid,
            Object {
                object_id: found.object_id.clone(),
                domain: target,
                ..Object::default()
            },
        );
        self.in_domain(target, |sync| {
            sync.sign_file_from(new_rid, cleared, Vec::new(), Some(origin))?;
            sync.mark_pair(pair);
            Ok::<_, SyncError>(())
        })?;
        self.in_domain(source, |sync| {
            // A text-mode note's patches go with it, which ends its lineage.
            let covers = if sync.in_text_mode(&rid) {
                let view = sync.live_ops(&rid).into_iter().collect();
                sync.covers_of(&rid, &view)
            } else {
                sync.edit_covers(&rid)
            };
            sync.sign_removal(rid, covers, DeleteReason::Moved, Some(moved_to))?;
            sync.mark_pair(pair);
            Ok::<_, SyncError>(())
        })?;
        Ok(new_rid)
    }

    fn mark_pair(&mut self, pair: MovePair) {
        if let Some(outgoing) = self.state.outbox.last_mut() {
            outgoing.pair = Some(pair);
        }
    }

    /// Handles a file capture found across a root from its object: moves
    /// it, or lists it for review. Returns how many records it signed.
    pub(super) fn crossing(
        &mut self,
        rid: Id,
        found: &Found,
        source: Option<Id>,
        target: Option<Id>,
    ) -> Result<usize, SyncError> {
        let path = found.file.relative_path.clone();
        // What still goes up for the old place's readers stops first, and
        // the next capture moves the file (§9).
        let waits = |o: &super::Outgoing| o.record.body.rid == rid && self.may_come_back(o);
        if self.goes_elsewhere(source, target) && self.outbox_of(source).iter().any(waits) {
            if let Some(object) = self.state.objects.get_mut(&rid) {
                object.local = Some(unread(found.local()));
            }
            self.in_domain(source, |sync| sync.take_back(&BTreeSet::from([rid])))?;
            self.undo_lone_pairs()?;
            return Ok(0);
        }
        if self.awaits_move(&rid) {
            self.skipped_now.push(self.skip_crossing(&path));
            return Ok(0);
        }
        let cleared = match self.clear_move(&rid, found, target)? {
            Move::Cleared(cleared) => cleared,
            Move::Asks(shown) => {
                self.ask_about_move(rid, &path, target, shown);
                self.skipped_now.push(self.skip_crossing(&path));
                return Ok(0);
            }
        };
        if !self.may_move(source, target) {
            self.skipped_now.push(self.skip_crossing(&path));
            return Ok(0);
        }
        if self.uncovered(&rid) {
            self.hold_uncovered_file(rid, found);
            return Ok(0);
        }
        // The file took another one's place, which goes away with your yes.
        let replaced = self.state.objects.iter().find_map(|(other, object)| {
            let there = object.local.as_ref().is_some_and(|l| l.path == path);
            (*other != rid && there).then_some(*other)
        });
        let mut signed = 2;
        if let Some(other) = replaced {
            self.end_hold(&other);
            let domain = self.object_domain(&other);
            self.in_domain(domain, |sync| {
                let covers = sync.delete_covers(&other);
                sync.sign_delete(other, covers, Gone::by_your_answer())
            })?;
            self.end_text(other)?;
            signed += 1;
        }
        self.sign_move(rid, cleared, target)?;
        self.answered_move(&rid, found);
        if let Some(domain) = target
            && !self.state.moved_in.iter().any(|(_, p)| *p == path)
        {
            self.state.moved_in.push((domain, path));
        }
        Ok(signed)
    }

    pub(super) fn ask_about_move(&mut self, rid: Id, path: &str, target: Option<Id>, shown: Shown) {
        self.reviews.push(MoveReview {
            rid,
            path: path.to_owned(),
            target,
            people: shown.people(),
            shown,
        });
    }

    /// The moves that wait for you, each with how many people it would
    /// show the file to.
    pub fn moves_for_review(&self) -> &[MoveReview] {
        &self.reviews
    }

    /// The files you moved into a restricted folder, whose earlier versions
    /// stay in the source domain's log (§9), each with its domain. The app
    /// shows them until you dismiss them.
    pub fn moved_in(&self) -> &[(Id, String)] {
        &self.state.moved_in
    }

    /// Dismisses the notice about files moved into a restricted folder.
    pub fn dismiss_moved_in(&mut self) -> Result<(), SyncError> {
        self.state.moved_in.clear();
        self.save()
    }

    /// Confirms a move that waited for review, as the question was `shown`;
    /// the next round signs it. What a look found since asks again.
    pub fn confirm_move(&mut self, rid: Id, shown: Shown) {
        self.confirmed_moves.entry(rid).or_default().push(shown);
    }

    /// Confirms the question about `rid` as it is now.
    #[cfg(feature = "test-hooks")]
    pub fn confirm_move_as_asked(&mut self, rid: Id) {
        let mut reviews = self.reviews.iter();
        if let Some(review) = reviews.find(|review| review.rid == rid) {
            self.confirm_move(rid, review.shown.clone());
        }
    }

    /// The files under held roots, each with how many people it would
    /// reach in the domain it would otherwise go to (§9).
    pub fn held_files(&self) -> Vec<HeldFile> {
        let Ok(listing) = self.engine.synced_listing() else {
            return Vec::new();
        };
        let mut held = Vec::new();
        for file in listing.files {
            let path = file.relative_path;
            let Some(root) = self
                .state
                .held_roots
                .iter()
                .find(|root| beneath(&path, &root.folder))
            else {
                continue;
            };
            let others: Vec<RecordedRoot> = self
                .state
                .roots
                .iter()
                .filter(|r| Some(r.domain) != root.domain)
                .cloned()
                .collect();
            let readers = self.people_gained(root.domain, domain_of(&path, &others));
            held.push(HeldFile {
                folder: root.folder.clone(),
                path,
                people: readers.len(),
                readers,
            });
        }
        held
    }

    /// Confirms where the files of a held `folder` go (§9): each goes to
    /// the domain its path falls in without the held root. Objects of a
    /// domain the device can still write move there. Those of a deleted
    /// domain, or one the device no longer reads, can't be signed out of
    /// it, so the next round uploads their files as new ones. `people` are
    /// those the question counted: a file that more people would read, or
    /// that holds text of another folder, gets a question of its own.
    pub fn confirm_held(&mut self, folder: &str, people: &BTreeSet<Id>) -> Result<(), SyncError> {
        let held: Vec<Option<Id>> = self
            .state
            .held_roots
            .iter()
            .filter(|root| root.folder == folder)
            .map(|root| root.domain)
            .collect();
        if held.is_empty() {
            return Err(SyncError::Invalid("no such held folder".into()));
        }
        self.state.held_roots.retain(|root| root.folder != folder);
        for domain in held.into_iter().flatten() {
            let device = self.credentials.keys.device();
            let writes = self
                .remote
                .as_ref()
                .is_some_and(|remote| remote.policy.head_snapshot().can_write(&device, &domain));
            let recorded = self
                .state
                .roots
                .iter()
                .position(|root| root.domain == domain && root.folder == folder);
            if let Some(index) = recorded {
                let root = self.state.roots.remove(index);
                if !writes {
                    self.forget_marker(&root)?;
                }
            }
            let rids: Vec<Id> = self
                .state
                .objects
                .iter()
                .filter(|(_, object)| {
                    object.domain == Some(domain)
                        && object
                            .local
                            .as_ref()
                            .is_some_and(|local| beneath(&local.path, folder))
                })
                .map(|(rid, _)| *rid)
                .collect();
            for rid in rids {
                if writes {
                    let local = self.state.objects.get(&rid).and_then(|o| o.local.as_ref());
                    let to = local.and_then(|local| domain_of(&local.path, &self.state.roots));
                    let shown = Shown::folder(domain, to, people.clone());
                    self.confirmed_moves.insert(rid, vec![shown]);
                } else {
                    self.state.objects.remove(&rid);
                }
            }
        }
        self.save()
    }

    /// Removes the marker file of a root that no longer stands.
    fn forget_marker(&mut self, root: &RecordedRoot) -> Result<(), SyncError> {
        let path = format!("{}/{}", root.folder, sync_protocol::matching::MARKER);
        if let Some(revision) = self.engine.hash_synced(&path).map_err(super::core)? {
            self.engine
                .delete_synced(&path, &revision)
                .map_err(super::core)?;
        }
        self.state.objects.remove(&root.rid);
        Ok(())
    }

    /// Signs the moves this device owes: each workspace-domain object that
    /// predates a domain it manages, once that domain's moves fall due
    /// here. The device that restricted a folder owes them at once; any
    /// other manager's device leaves it `move_wait` first (§9). Returns how
    /// many records it signed.
    pub(super) fn finish_moves(&mut self) -> Result<usize, SyncError> {
        self.take_back_uploads()?;
        for domain in self.loaded_domains() {
            self.in_domain(Some(domain), Self::take_back_uploads)?;
        }
        self.undo_lone_pairs()?;
        let Some(remote) = self.remote.as_ref() else {
            return Ok(0);
        };
        let snapshot = remote.policy.head_snapshot();
        let own = self.credentials.account;
        let managed: Vec<RecordedRoot> = self
            .state
            .roots
            .iter()
            .filter(|root| snapshot.manages(&own, &root.domain))
            .filter(|root| {
                !self
                    .state
                    .held_roots
                    .iter()
                    .any(|held| held.domain == Some(root.domain))
            })
            .cloned()
            .collect();
        let mut signed = 0;
        for root in managed {
            let rids: Vec<Id> = self
                .state
                .objects
                .iter()
                .filter(|(rid, object)| {
                    object.domain.is_none()
                        && !self.state.held.contains_key(rid)
                        && object
                            .local
                            .as_ref()
                            .is_some_and(|local| beneath(&local.path, &root.folder))
                        && self.awaits_move(rid)
                        && !self.uncovered(rid)
                })
                .map(|(rid, _)| *rid)
                .collect();
            if rids.is_empty() {
                self.state.move_due.remove(&root.domain);
                continue;
            }
            let wait = self.move_wait.as_secs();
            let due = *self
                .state
                .move_due
                .entry(root.domain)
                .or_insert_with(|| unix_now() + wait);
            if unix_now() < due || !self.may_move(None, Some(root.domain)) {
                continue;
            }
            for rid in rids {
                let Some(path) = self.state.objects[&rid]
                    .local
                    .as_ref()
                    .map(|l| l.path.clone())
                else {
                    continue;
                };
                let Ok(found) = self.found_on_disk(&path) else {
                    continue;
                };
                let target = Some(root.domain);
                let cleared = match self.clear_move(&rid, &found, target)? {
                    Move::Cleared(cleared) => cleared,
                    Move::Asks(shown) => {
                        self.ask_about_move(rid, &path, target, shown);
                        continue;
                    }
                };
                self.sign_move(rid, cleared, target)?;
                self.answered_move(&rid, &found);
                // The note leaves text mode here (§22), or its open document
                // would write the file again at a path outside the folder.
                #[cfg(feature = "test-hooks")]
                if self.leaves_copies {
                    signed += 2;
                    continue;
                }
                self.end_text(rid)?;
                signed += 2;
            }
        }
        Ok(signed)
    }

    /// The local file of an object whose move this page brings is the new
    /// object's now, when the move's source is what the device holds: the
    /// same bytes, or the same frontmatter ID, so a member of the target
    /// domain can't take another object's file by naming it (§9).
    pub(super) fn arrive(&mut self, moved: Id, origin: Origin) -> Result<(), SyncError> {
        // A copy that holds more than the move brings waits for your answer.
        if self.holds_more(&origin.rid, &moved) || self.bring_late_words(moved, origin.rid)? {
            return self.source_left(moved, origin.rid);
        }
        // The delete says which of your words the mover saw, and it's on
        // its way. Until then the note keeps its file.
        if self.in_text_mode(&origin.rid)
            && self.seen_by_mover(&origin.rid, &moved).is_none()
            && self.typed_here(origin.rid)?
        {
            return Ok(());
        }
        let Some(source) = self.state.objects.get(&origin.rid) else {
            return Ok(());
        };
        let same_domain = self.domain_id(source.domain) == origin.domain;
        let new = &self.state.objects[&moved];
        let state = new
            .states
            .iter()
            .find_map(|(key, state)| state.content.as_ref().map(|c| (*key, c)));
        let same = source.local.as_ref().is_some_and(|local| {
            state.is_some_and(|(_, c)| {
                c.revision == local.revision
                    || (!c.object_id.is_empty() && c.object_id == source.object_id)
            })
        });
        let created = state.map(|(key, c)| (key, c.revision, c.path.clone()));
        // The same file at the same path is the state the device's edits
        // build on.
        let base = source.local.as_ref().and_then(|local| {
            state
                .filter(|(_, c)| c.revision == local.revision && c.path == local.path)
                .map(|(key, _)| key)
        });
        // An edit that sync hasn't read yet builds on that state too, so the
        // file goes with the note.
        let follows = source.local.as_ref().and_then(|local| {
            state
                .filter(|(_, c)| c.revision == local.revision && c.path != local.path)
                .filter(|_| self.local_edit(&origin.rid))
                .map(|(key, c)| (key, c.path.clone()))
        });
        if same_domain && same && new.local.is_none() {
            let local = self
                .state
                .objects
                .get_mut(&origin.rid)
                .and_then(|o| o.local.take());
            let (local, base) = match (local, follows) {
                (Some(local), Some((key, path))) => match self.carry_edit(&local, &path) {
                    Some(carried) => (Some(carried), Some(key)),
                    None => (Some(local), base),
                },
                (local, _) => (local, base),
            };
            // Bytes the move didn't bring wait before more people read them.
            let from = self.state.objects.get(&origin.rid).and_then(|o| o.domain);
            let to = self.state.objects.get(&moved).and_then(|o| o.domain);
            let edit = match (&local, created) {
                (Some(local), Some((key, revision, path))) if self.reaches_more(from, to) => {
                    let edit = self.edit_past(local, revision);
                    edit.map(|edit| (self.wait_at(edit, &path, from), key))
                }
                _ => None,
            };
            let (local, base) = match &edit {
                Some((edit, key)) => (Some(edit.clone()), Some(*key)),
                None => (local, base),
            };
            if let Some(object) = self.state.objects.get_mut(&moved) {
                object.local = local;
                object.base = base;
            }
            if let Some((edit, _)) = edit {
                self.hold_for_more_people(moved, edit);
            }
            // Its open document would write the file again at the old place.
            #[cfg(feature = "test-hooks")]
            let ends = !self.leaves_copies;
            #[cfg(not(feature = "test-hooks"))]
            let ends = true;
            if ends && self.in_text_mode(&origin.rid) {
                self.end_text(origin.rid)?;
            }
        }
        self.source_left(moved, origin.rid)
    }

    /// The file at `local` as it is on disk, when it holds other bytes than
    /// `created`. One that doesn't read now may hold anything.
    fn edit_past(&self, local: &Local, created: Digest) -> Option<Local> {
        match self.found_on_disk(&local.path) {
            Ok(found) => (found.revision != created).then(|| found.local()),
            Err(_) => {
                let gone = matches!(super::stat(&self.engine, &local.path), Ok(None));
                (!gone).then(|| local.clone())
            }
        }
    }

    /// Moves `edit`, which waits for your answer, to `path`, where the owner
    /// moved its note out of `from`: at the old place, a yes would bring the
    /// note back there for everyone.
    fn wait_at(&mut self, edit: Local, path: &str, from: Option<Id>) -> Local {
        if edit.path == path {
            return edit;
        }
        // A chat can read the file as soon as it's there.
        if let Some(from) = from {
            self.engine.expect_restricted_at(path, &from.to_hex());
            self.authors_dirty = true;
        }
        self.carry_edit(&edit, path).unwrap_or(edit)
    }

    /// Whether a window that shows `source` may go on with `moved`, which a
    /// delete names: it's the same note by its bytes or its frontmatter ID,
    /// as in [`Self::arrive`], since the delete's author can name any note.
    /// What the window hasn't saved goes along, so nobody else may read it
    /// there (§9).
    pub(super) fn goes_on_as(&self, source: &Id, moved: &Id) -> bool {
        let objects = &self.state.objects;
        let (Some(old), Some(new)) = (objects.get(source), objects.get(moved)) else {
            return false;
        };
        let held = old.local.as_ref().map(|local| local.revision);
        let same = new.states.values().any(|state| {
            state.content.as_ref().is_some_and(|c| {
                let same_id = !c.object_id.is_empty() && c.object_id == old.object_id;
                !c.delete && (same_id || Some(c.revision) == held)
            })
        });
        same && !self.reaches_more(old.domain, new.domain)
    }

    /// Signs a delete of the note at `path` that says it became the one at
    /// `target`, which it never did.
    #[cfg(feature = "test-hooks")]
    pub fn sign_false_move(&mut self, path: &str, target: &str) -> Result<(), SyncError> {
        let missing = || SyncError::Invalid("no such note".into());
        let rid = self.rid_at(path).ok_or_else(missing)?;
        let target = self.rid_at(target).ok_or_else(missing)?;
        let origin = Origin {
            domain: self.domain_id(self.object_domain(&target)),
            rid: target,
        };
        let domain = self.object_domain(&rid);
        self.in_domain(domain, |sync| {
            let covers = sync.edit_covers(&rid);
            sync.sign_removal(rid, covers, DeleteReason::Moved, Some(origin))
        })
    }

    /// Holds the file at `local`, as it is on disk now, for `moved`, whose
    /// place more people read than the one it was edited in.
    fn hold_for_more_people(&mut self, moved: Id, local: Local) {
        match self.found_on_disk(&local.path) {
            Ok(found) => self.hold_copy(moved, &found),
            Err(_) => self.hold_file(moved, local),
        }
    }

    /// Lets the delete of `source` settle, if it waited for `moved`.
    fn source_left(&mut self, moved: Id, source: Id) -> Result<(), SyncError> {
        if self.state.deferred_moves.get(&source) == Some(&moved) {
            self.state.deferred_moves.remove(&source);
            self.state.moved_away.push(source);
        }
        Ok(())
    }

    /// Whether `source` waits for your answer with other bytes than any
    /// state of `moved` has.
    fn holds_more(&self, source: &Id, moved: &Id) -> bool {
        let Some(held) = self.state.held.get(source) else {
            return false;
        };
        let mut states = self.state.objects[moved].states.values();
        !states.any(|state| {
            let content = state.content.as_ref();
            content.is_some_and(|c| !c.delete && c.revision == held.revision)
        })
    }

    /// The last record of this device that the delete of `source` covers,
    /// once a delete that names `moved` arrived.
    fn seen_by_mover(&self, source: &Id, moved: &Id) -> Option<u64> {
        let own = self.credentials.keys.device();
        let states = self.state.objects.get(source)?.states.values();
        states
            .filter(|state| {
                let content = state.content.as_ref();
                content.is_some_and(|c| c.delete && c.moved == Some(*moved))
            })
            .map(|state| {
                let covers = state.covers.iter().filter(|c| c.device == own);
                covers.map(|c| c.counter).max().unwrap_or(0)
            })
            .max()
    }

    /// Gives `moved` the words this device typed in the text-mode note
    /// `source` that the mover hadn't seen. Its file then holds an edit of
    /// the moved note, which the next capture signs there, or which waits
    /// for your answer when the move reaches more people. Returns whether
    /// it did.
    pub(super) fn bring_late_words(&mut self, moved: Id, source: Id) -> Result<bool, SyncError> {
        let Some(seen) = self.seen_by_mover(&source, &moved) else {
            return Ok(false);
        };
        let held = &self.state.held;
        if held.contains_key(&source) || held.contains_key(&moved) || !self.in_text_mode(&source) {
            return Ok(false);
        }
        let Some(new) = self.state.objects.get(&moved) else {
            return Ok(false);
        };
        // What the move wrote is the state the words build on. A later edit
        // of the note meets them as a conflict.
        let created = new.states.iter().find_map(|(key, state)| {
            let content = state.content.as_ref()?;
            let first = state.covers.is_empty() && !content.delete;
            first.then(|| (*key, content.path.clone(), content.revision))
        });
        let Some((key, path, revision)) = created else {
            return Ok(false);
        };
        let there = new.local.clone();
        if there.is_some() && (self.local_edit(&moved) || self.in_text_mode(&moved)) {
            return Ok(false);
        }
        let from = self.state.objects.get(&source).and_then(|o| o.domain);
        let to = self.state.objects.get(&moved).and_then(|o| o.domain);
        // A chat can read the note as soon as the words are there.
        let wider = self.reaches_more(from, to);
        if let Some(from) = from.filter(|_| wider) {
            let at = there.as_ref().map_or(&path, |there| &there.path);
            self.engine.expect_restricted_at(at, &from.to_hex());
            self.authors_dirty = true;
        }
        if !self.write_late_words(source, seen)? {
            return Ok(false);
        }
        let old = self.state.objects.get(&source);
        let Some(old) = old
            .and_then(|o| o.local.clone())
            .filter(|l| l.revision != revision)
        else {
            return Ok(false);
        };
        let local = match there {
            // The moved note has its file already, so the words go there.
            Some(there) => {
                let bytes = self.engine.read_synced(&old.path).map_err(core)?;
                let Some(bytes) = bytes.filter(|bytes| hash(bytes) == old.revision) else {
                    return Ok(false);
                };
                match self.place(&moved, &there.path, &Body::Bytes(bytes), old.revision) {
                    Ok(()) => {}
                    Err(SyncError::FileChanged) => return Ok(false),
                    Err(error) => return Err(error),
                }
                self.engine.goes_on_at(&old.path, &there.path);
                let done = self.engine.delete_synced(&old.path, &old.revision.to_hex());
                if let Err(error) = done {
                    tracing::warn!(%error, "a note that moved left its old file");
                }
                let now = self.state.objects.get(&moved);
                now.and_then(|o| o.local.clone()).unwrap_or(there)
            }
            None if old.path != path => self.carry_edit(&old, &path).unwrap_or(old),
            None => old,
        };
        if let Some(object) = self.state.objects.get_mut(&source) {
            object.local = None;
        }
        if let Some(object) = self.state.objects.get_mut(&moved) {
            object.base = Some(key);
            // The next look reads the file again, whatever its date.
            object.local = Some(if wider {
                local.clone()
            } else {
                Local {
                    revision,
                    modified_ns: 0,
                    ..local.clone()
                }
            });
        }
        if wider {
            self.hold_for_more_people(moved, local);
        }
        self.end_text(source)?;
        Ok(true)
    }

    /// Moves the edited file at `local` to `path`, where its note went,
    /// unless another file is there. What it held before the edit stays its
    /// journaled revision, so the next capture finds the edit.
    fn carry_edit(&self, local: &Local, path: &str) -> Option<Local> {
        // The move itself refuses a place it can't use, so only a file that
        // is there for sure keeps the edit where it was.
        if matches!(super::stat(&self.engine, path), Ok(Some(_))) {
            return None;
        }
        let now = self.engine.hash_synced(&local.path).ok()??;
        if let Err(error) = self.engine.move_synced(&local.path, path, &now) {
            tracing::warn!(%error, "an edited file stayed where its note was");
            return None;
        }
        Some(Local {
            path: path.to_owned(),
            ..local.clone()
        })
    }

    /// Whether a reason-2 delete that names `target` waits for the target
    /// domain: the device reads it and hasn't seen the new object (§9).
    pub(super) fn defers_delete(&self, target: &Origin) -> bool {
        let device = self.credentials.keys.device();
        let reads = self
            .remote
            .as_ref()
            .is_some_and(|r| r.policy.head_snapshot().can_read(&device, &target.domain));
        reads && !self.state.objects.contains_key(&target.rid)
    }

    /// Ends the wait of the deletes in `before`, whose moves a whole pull
    /// since then didn't bring: the mover's two records reach the server
    /// together, so the other half isn't coming, or this device can't read
    /// it any more. A note you typed in asks, and any other settles as a
    /// delete, unless a folder this device may read has no key here yet.
    pub(super) fn end_stalled_moves(
        &mut self,
        before: &BTreeSet<Id>,
        waits_for_key: bool,
    ) -> Result<(), SyncError> {
        let stalled: Vec<Id> = before
            .iter()
            .filter(|rid| self.state.deferred_moves.contains_key(rid))
            .copied()
            .collect();
        if self.active.is_some()
            || stalled.is_empty()
            || (!waits_for_key && !self.pulled_everything())
        {
            return Ok(());
        }
        let keyless = waits_for_key || self.lacks_a_domain();
        let mut settled = Vec::new();
        for rid in stalled {
            if self.hold_stalled_move(rid)? {
                self.state.deferred_moves.remove(&rid);
            } else if !keyless {
                self.state.deferred_moves.remove(&rid);
                self.state.moved_away.push(rid);
                settled.push(rid);
            }
        }
        self.settle_moved_away()?;
        // An open document would write the deleted file again.
        for rid in settled {
            let domain = self.object_domain(&rid);
            self.in_domain(domain, |sync| sync.text_settle(rid))?;
        }
        Ok(())
    }

    /// Whether the device has every record of each domain it reads, as far
    /// as the last pull told.
    fn pulled_everything(&mut self) -> bool {
        let mut whole = self.state.log.cursor >= self.state.log.head;
        for domain in self.loaded_domains() {
            self.swap_domain(domain);
            whole &= self.state.log.cursor >= self.state.log.head;
            self.swap_domain(domain);
        }
        whole
    }

    /// Whether the policy lets this device read a restricted domain that
    /// isn't open here.
    fn lacks_a_domain(&self) -> bool {
        let device = self.credentials.keys.device();
        let loaded = self.loaded_domains();
        self.remote.as_ref().is_some_and(|remote| {
            let policy = remote.policy.head_snapshot();
            let mut domains = policy.domains.iter();
            domains.any(|(domain, d)| {
                d.restricted && policy.can_read(&device, domain) && !loaded.contains(domain)
            })
        })
    }

    /// Settles the deletes whose moves arrived.
    pub(super) fn settle_moved_away(&mut self) -> Result<(), SyncError> {
        for rid in std::mem::take(&mut self.state.moved_away) {
            let domain = self.object_domain(&rid);
            self.in_domain(domain, |sync| sync.settle(rid, &BTreeMap::new()))?;
        }
        Ok(())
    }

    /// The frame that holds `domain`'s records, `None` for the workspace
    /// domain.
    fn frame_of(&self, domain: Id) -> Option<Id> {
        (domain != self.workspace_domain()).then_some(domain)
    }

    fn outbox_of(&self, frame: Option<Id>) -> &[super::Outgoing] {
        match frame {
            None => &self.state.outbox,
            Some(domain) => self
                .state
                .restricted
                .get(&domain)
                .map_or(&[], |f| f.outbox.as_slice()),
        }
    }

    fn frames(&self) -> Vec<Option<Id>> {
        std::iter::once(None)
            .chain(self.state.restricted.keys().copied().map(Some))
            .collect()
    }

    /// The pairs at the outboxes' heads, target first, up to a push's
    /// size: a move's two records leave together or not at all.
    fn pair_batch(&self) -> Vec<Signed<Operation>> {
        let mut at: BTreeMap<Option<Id>, usize> = BTreeMap::new();
        let mut batch = Vec::new();
        let mut size = 0;
        loop {
            let heads: Vec<(Option<Id>, &super::Outgoing)> = self
                .frames()
                .into_iter()
                .filter_map(|frame| {
                    let index = at.get(&frame).copied().unwrap_or(0);
                    let box_ref = self.outbox_of(frame);
                    box_ref.get(index).map(|o| (frame, o))
                })
                .collect();
            let found = heads.iter().find_map(|(frame, head)| {
                let pair = head.pair?;
                heads
                    .iter()
                    .find(|(other, o)| other != frame && o.pair == Some(pair))
                    .map(|(other, o)| ((*frame, *head), (*other, *o), pair))
            });
            let Some(((a_frame, a), (b_frame, b), pair)) = found else {
                return batch;
            };
            let (target, source) = if a.record.body.rid == pair.target {
                ((a_frame, a), (b_frame, b))
            } else {
                ((b_frame, b), (a_frame, a))
            };
            let len = RecordRef::Operation(target.1.record.clone())
                .to_bytes()
                .len()
                + RecordRef::Operation(source.1.record.clone())
                    .to_bytes()
                    .len();
            if !batch.is_empty() && size + len > MAX_BODY - PUSH_MARGIN {
                return batch;
            }
            size += len;
            batch.push(target.1.record.clone());
            batch.push(source.1.record.clone());
            *at.entry(target.0).or_default() += 1;
            *at.entry(source.0).or_default() += 1;
        }
    }

    /// Pushes the moves at the outboxes' heads, each pair in one push. A
    /// refused record goes through the same handling as any record of its
    /// domain, and a pair that loses a half comes undone: the file goes
    /// back to its object, and the next round tries again. Returns how many
    /// records the server acknowledged.
    pub(super) async fn push_pairs(
        &mut self,
        service: &mut SyncService,
    ) -> Result<usize, SyncError> {
        let mut acknowledged = 0;
        let mut attempts = 0;
        loop {
            let batch = self.pair_batch();
            if batch.is_empty() {
                return Ok(acknowledged);
            }
            attempts += 1;
            if attempts > 64 {
                // The rest goes next round, after the pull.
                self.pushes_left = true;
                return Ok(acknowledged);
            }
            // Someone may have restricted a folder meanwhile.
            if !self.may_send()? {
                return Ok(acknowledged);
            }
            let record_bytes: u64 = batch.iter().map(|r| r.body.ciphertext.0.len() as u64).sum();
            let records: Vec<RecordRef> = batch.iter().cloned().map(RecordRef::Operation).collect();
            let wire_bytes: u64 = records.iter().map(|r| r.to_bytes().len() as u64).sum();
            let workspace = self.state.workspace;
            match service.client().push_once(workspace, records).await {
                Ok(Pushed::Wait(wait)) => {
                    self.wait_to_send(wait).await?;
                    return Ok(acknowledged);
                }
                Ok(Pushed::Taken(response)) => {
                    for (record, receipt) in batch.iter().zip(response.receipts.0.iter()) {
                        let frame = self.frame_of(record.body.domain);
                        self.in_domain(frame, |sync| {
                            let outgoing = sync.state.outbox.remove(0);
                            sync.acknowledge(outgoing, receipt)
                        })?;
                    }
                    let (rem_files, rem_bytes) = self.remaining_upload_work();
                    self.progress.note_upload_records_sent(
                        batch.len(),
                        record_bytes,
                        wire_bytes,
                        rem_files,
                        rem_bytes,
                    );
                    acknowledged += batch.len();
                    attempts = 0;
                    self.save()?;
                    let accepted = self.state.policy.last().map_or(0, |c| c.body.revision);
                    if response.policy_revision > accepted {
                        self.refresh(service).await?;
                    }
                }
                Err(SyncError::Refused { code, detail, .. }) => {
                    let failure = detail
                        .as_deref()
                        .and_then(|d| PushFailureDetail::from_bytes(d).ok());
                    let index = failure.as_ref().map_or(0, |f| f.record_index as usize);
                    let Some(record) = batch.get(index) else {
                        return Err(SyncError::Refused {
                            code,
                            status: 0,
                            detail: None,
                        });
                    };
                    let domain = record.body.domain;
                    let frame = self.frame_of(domain);
                    let position = batch[..index]
                        .iter()
                        .filter(|r| r.body.domain == domain)
                        .count();
                    let record_code = failure.as_ref().map_or(code.clone(), |f| f.code.0.clone());
                    if record_code == "not_found" {
                        self.refresh(service).await?;
                        // A pair's two records sit side by side.
                        if self.undo_moves_of_deleted(&batch[..index - index % 2])? {
                            continue;
                        }
                    }
                    let record_detail = failure
                        .as_ref()
                        .and_then(|f| f.record_detail.as_ref().map(|d| d.0.clone()));
                    let mut before = self.open_pairs();
                    self.taken_pairs.clear();
                    if let Some(frame) = frame {
                        self.swap_domain(frame);
                    }
                    let handled = self
                        .refused_at(service, position, &record_code, record_detail)
                        .await;
                    if let Some(frame) = frame {
                        self.swap_domain(frame);
                    }
                    before.retain(|pair, _| !self.taken_pairs.contains(pair));
                    self.undo_broken_pairs(&before)?;
                    self.save()?;
                    handled?;
                }
                Err(error) => {
                    self.sending.unanswered = true;
                    self.look_again();
                    return Err(error);
                }
            }
        }
    }

    /// How many records of each pair wait, across the outboxes.
    fn open_pairs(&self) -> BTreeMap<MovePair, usize> {
        let mut pairs = BTreeMap::new();
        for frame in self.frames() {
            for outgoing in self.outbox_of(frame) {
                if let Some(pair) = outgoing.pair {
                    *pairs.entry(pair).or_default() += 1;
                }
            }
        }
        pairs
    }

    /// Undoes each pair of `before` that lost a record: drops its other
    /// half, and hands the file back to the source object.
    fn undo_broken_pairs(&mut self, before: &BTreeMap<MovePair, usize>) -> Result<(), SyncError> {
        let now = self.open_pairs();
        for pair in before.keys() {
            if now.get(pair) == Some(&2) {
                continue;
            }
            self.undo_pair(pair)?;
        }
        Ok(())
    }

    /// Undoes the moves in and out of folders that aren't restricted any
    /// more: the server takes neither record of one, and they'd hold up
    /// everything behind them. It may hold the records `ahead` of the one
    /// it refused, so their moves stay. Returns whether it undid any.
    fn undo_moves_of_deleted(&mut self, ahead: &[Signed<Operation>]) -> Result<bool, SyncError> {
        let ahead: BTreeSet<Id> = ahead.iter().map(|record| record.body.rid).collect();
        let pairs: BTreeSet<MovePair> = self
            .frames()
            .into_iter()
            .filter(|frame| self.is_deleted(*frame))
            .flat_map(|frame| self.outbox_of(frame))
            .filter_map(|outgoing| outgoing.pair)
            .filter(|pair| !ahead.contains(&pair.target))
            .collect();
        for pair in &pairs {
            self.undo_pair(pair)?;
        }
        self.save()?;
        Ok(!pairs.is_empty())
    }

    /// Drops what waits to go to folders that aren't restricted any more,
    /// but for the halves of moves. The files keep it and wait for you.
    pub(super) fn forget_what_went_to_deleted(&mut self) {
        let mut deleted = self.frames();
        deleted.retain(|frame| self.is_deleted(*frame));
        for frame in deleted {
            self.in_domain(frame, |sync| {
                let alone = |sync: &Self| sync.state.outbox.iter().position(|o| o.pair.is_none());
                while let Some(index) = alone(sync) {
                    sync.take_outgoing(index);
                }
            });
        }
    }

    /// Whether the policy this device accepted no longer has `domain`.
    fn is_deleted(&self, domain: Option<Id>) -> bool {
        domain.is_some_and(|domain| {
            self.remote.as_ref().is_some_and(|remote| {
                let policy = remote.policy.head_snapshot();
                !policy.domains.contains_key(&domain)
            })
        })
    }

    /// Drops the records of `pair` that wait, and hands the file back to
    /// the source object.
    fn undo_pair(&mut self, pair: &MovePair) -> Result<(), SyncError> {
        for frame in self.frames() {
            let deleted = self.is_deleted(frame);
            self.in_domain(frame, |sync| {
                if let Some(index) = sync.state.outbox.iter().position(|o| o.pair == Some(*pair)) {
                    let rejected = sync.take_outgoing(index);
                    // Nothing goes out there again.
                    if !deleted {
                        sync.reseal_replacing_or_end(index, &rejected.record)?;
                    }
                }
                Ok::<_, SyncError>(())
            })?;
        }
        // What waits for space is the file's move, whichever object
        // holds it next.
        if self.state.waiting_for_space.remove(&pair.target) {
            self.state.waiting_for_space.insert(pair.source);
        }
        let local = self
            .state
            .objects
            .remove(&pair.target)
            .and_then(|object| object.local);
        if let Some(object) = self.state.objects.get_mut(&pair.source) {
            object.delete_again = false;
            if let Some(local) = local {
                object.local = Some(unread(local));
            }
        }
        Ok(())
    }

    /// Undoes each pair with one record left in the outboxes, as after a
    /// refusal outside a pair's push. Returns how many it undid.
    pub(super) fn undo_lone_pairs(&mut self) -> Result<usize, SyncError> {
        let lone: BTreeMap<MovePair, usize> = self
            .open_pairs()
            .into_iter()
            .filter(|(_, records)| *records < 2)
            .collect();
        if !lone.is_empty() {
            self.undo_broken_pairs(&lone)?;
            self.save()?;
        }
        Ok(lone.len())
    }

    /// Whether `outgoing` lists a blob that holds a file, not a note's text.
    fn carries_file(&self, outgoing: &super::Outgoing) -> bool {
        let body = &outgoing.record.body;
        let key = super::OpKey {
            device: body.device,
            counter: body.counter,
        };
        outgoing.upload.is_some()
            && !outgoing.rewrite
            && self
                .state
                .objects
                .get(&body.rid)
                .and_then(|object| object.states.get(&key)?.content.as_ref())
                .is_some_and(|content| content.text.is_none())
    }

    /// Takes back what the active domain's outbox holds of each file that
    /// now sits where fewer people read. A folder can become restricted
    /// while a large file goes up or while the device is offline, so this
    /// looks again just before the records go out: only a record makes a
    /// file readable (§9). The file stays, and goes out again under its new
    /// folder's key.
    pub(super) fn take_back_uploads(&mut self) -> Result<(), SyncError> {
        if self.state.roots.is_empty() {
            return Ok(());
        }
        let rids: BTreeSet<Id> = self
            .state
            .outbox
            .iter()
            .filter(|outgoing| self.may_come_back(outgoing) && self.left_for_fewer(outgoing))
            .map(|outgoing| outgoing.record.body.rid)
            .collect();
        self.take_back(&rids)
    }

    /// Whether the file `outgoing` writes now belongs to fewer people than
    /// read the active domain, or an attachment may: it left its place in
    /// the workspace domain, and only the next capture finds where to, or
    /// the workspace's folder isn't there to tell.
    fn left_for_fewer(&self, outgoing: &super::Outgoing) -> bool {
        let rid = outgoing.record.body.rid;
        let local = self.state.objects.get(&rid).and_then(|o| o.local.as_ref());
        let gone = || match local {
            Some(local) => match super::stat(&self.engine, &local.path) {
                Ok(there) => there.is_none(),
                Err(_) => !self.engine.is_there(),
            },
            None => true,
        };
        self.belongs_to_fewer(&rid)
            || self.wrote_inside(outgoing)
            || (self.carries_file(outgoing)
                && self.active.is_none()
                && outgoing.pair.is_none()
                && gone())
    }

    /// Takes the records of `rids` out of the active domain's outbox. An
    /// object the server never had starts again as a new one where its file
    /// sits. A move that loses a record here comes undone.
    fn take_back(&mut self, rids: &BTreeSet<Id>) -> Result<(), SyncError> {
        if rids.is_empty() {
            return Ok(());
        }
        let mut gap = None;
        let mut again = Vec::new();
        for rid in rids {
            let mut outbox = self.state.outbox.iter();
            let was_inside = outbox.any(|o| o.record.body.rid == *rid && self.wrote_inside(o));
            let paired = self.take_records_out(*rid, &mut gap)?;
            let never_sent = |object: &Object| object.states.is_empty();
            if !paired
                && !self.state.held.contains_key(rid)
                && self.state.objects.get(rid).is_some_and(never_sent)
            {
                again.push((*rid, was_inside));
            }
        }
        self.close_gap(gap)?;
        for (rid, was_inside) in again {
            self.start_again(rid, was_inside)?;
        }
        self.save()
    }

    /// Where the placement rules put `rid`'s file, with the §9 exception
    /// for an object that waits for its move. The exception gives way to
    /// the root's own objects: a waiting object never takes a path from one.
    pub(super) fn placement_with_exception(&self, rid: &Id, path: &str) -> Placement {
        let keeps_path = self.awaiting_root(rid, path).is_some_and(|root| {
            !self.state.objects.iter().any(|(other, object)| {
                other != rid
                    && object.domain == Some(root.domain)
                    && object
                        .local
                        .as_ref()
                        .is_some_and(|local| collide(path, &local.path))
            })
        });
        if keeps_path {
            return Placement::At(path.to_owned());
        }
        self.placement_of(rid, path)
    }
}

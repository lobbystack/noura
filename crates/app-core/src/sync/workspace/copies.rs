//! Text that this device last knew in a domain fewer people read
//! (docs/workspace-format/sync-v2.md §9). Before a file's bytes are sealed
//! for a domain, [`WorkspaceSync::clear`] asks whether they, or the
//! file they replace, last belonged to a narrower one. If so the file waits
//! for you and everything else goes on syncing. The records decide: the
//! move a delete names, the frontmatter ID, the revisions an object had, and
//! the path a move left.
//!
//! Noura 0.7.1 also wrote a moved file again at its old place, still mapped
//! to the source object. Such a copy goes to the trash when the object it
//! became still stands and sync carried the same bytes, and waits otherwise.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use local_core::{SyncedFile, SyncedListing};
use sync_protocol::matching::{domain_of, fold};
use sync_protocol::messages::EntryRecord;
use sync_protocol::records::{Content, PayloadKind};
use sync_protocol::types::{Digest, Id};

use super::super::{SyncError, SyncService, random};
use super::capture::Found;
use super::cleared::Cleared;
use super::moves::unread;
use super::rebuild::{HeldChoice, new_identity};
use super::settle::{Bodies, Body};
use super::state::{Content as Carried, Local, Object, OpKey, StateInfo};
use super::traces::Trace;
use super::unread::Gone;
use super::{WorkspaceSync, carried, core};

/// The restricted domains a file may have left for a place this device can't
/// tell.
#[derive(Debug, Default)]
pub(super) struct Strays {
    /// Those a file left, or where one was replaced.
    gone: BTreeSet<Id>,
    /// Those of them whose file had no ID.
    unknown: BTreeSet<Id>,
}

impl Strays {
    /// Those `file` could come from.
    pub(super) fn for_file(&self, file: &SyncedFile) -> impl Iterator<Item = &Id> {
        match file.file_id {
            Some(_) => self.unknown.iter(),
            None => self.gone.iter(),
        }
    }
}

impl WorkspaceSync {
    /// The delete that took `rid`'s object away, when nothing else stands:
    /// this device's own, whatever else it covered, or another device's
    /// that moved the object to another domain.
    fn signed_away(&self, rid: &Id) -> Option<OpKey> {
        let own = self.credentials.keys.device();
        let object = self.state.objects.get(rid)?;
        let deletes = |key: &OpKey| {
            let content = object.states.get(key)?.content.as_ref()?;
            content.delete.then_some(content)
        };
        // An ordinary delete leaves no copy: what the file holds after it is
        // an edit of the object.
        if standing_delete(object).is_none_or(|c| c.told && c.moved.is_none()) {
            return None;
        }
        let last = object.states.keys().filter(|key| key.device == own);
        if let Some(key) = last.max_by_key(|key| key.counter)
            && deletes(key).is_some()
        {
            let covers = &object.states[key].covers;
            let covered = |op: &OpKey| {
                (op.device == own && op.counter < key.counter)
                    || covers
                        .iter()
                        .any(|c| c.device == op.device && c.counter >= op.counter)
            };
            let live = self.live_ops(rid);
            let gone = live
                .iter()
                .all(|op| op == key || covered(op) || deletes(op).is_some());
            let started = object
                .base
                .is_none_or(|base| base == *key || covered(&base));
            if gone && started {
                return Some(*key);
            }
        }
        let live = self.live_ops(rid);
        let key = *live
            .iter()
            .max_by_key(|key| object.states.get(key).map(|s| s.seq))?;
        let content = deletes(&key)?;
        (live.iter().all(|op| deletes(op).is_some())
            && (content.moved.is_some() || self.became(rid) != Some(*rid)))
        .then_some(key)
    }

    /// Whether `rid` still has a file though its object went away: the file
    /// is a copy, and an edit to it is no edit of the object.
    pub(super) fn is_left_copy(&self, rid: &Id) -> bool {
        #[cfg(feature = "test-hooks")]
        if self.leaves_copies {
            return false;
        }
        if self.state.held.get(rid).is_some_and(|held| held.copy) {
            return true;
        }
        let object = self.state.objects.get(rid);
        object.is_some_and(|object| {
            object.local.is_some()
                && object.states.values().any(|state| {
                    let content = state.content.as_ref();
                    content.is_some_and(|content| content.delete)
                })
                && self.signed_away(rid).is_some()
        })
    }

    /// The object `rid` is now, following each move to another domain that
    /// stands: `rid` itself when none does, and `None` when this device
    /// doesn't know the last one.
    fn became(&self, rid: &Id) -> Option<Id> {
        let mut at = *rid;
        let mut seen = BTreeSet::from([at]);
        loop {
            let object = self.state.objects.get(&at)?;
            let next = match standing_delete(object) {
                None => return Some(at),
                Some(delete) if delete.told || delete.moved.is_some() => match delete.moved {
                    None => return Some(at),
                    Some(next) => next,
                },
                Some(_) => match self.lookalike_of(object) {
                    None => return Some(at),
                    Some(next) => next,
                },
            };
            if !seen.insert(next) {
                return Some(at);
            }
            at = next;
        }
    }

    /// The restricted domain that `rid` moved to, as far as this device
    /// knows.
    pub(super) fn moved_to(&self, rid: &Id) -> Option<Id> {
        let now = self.became(rid).filter(|now| now != rid)?;
        self.object_domain(&now)
    }

    /// The object in another domain that `object` became, for a delete
    /// 0.7.1 recorded without its reason: by the frontmatter ID or the
    /// bytes, or by the name of a file that is still mapped to it.
    fn lookalike_of(&self, object: &Object) -> Option<Id> {
        let names: Vec<String> = object
            .states
            .values()
            .filter_map(|state| state.content.as_ref())
            .filter(|content| !content.delete)
            .map(|content| file_name(&content.path))
            .collect();
        let find = |by_name: bool| {
            let contents = object.states.values().filter_map(|s| s.content.as_ref());
            let mut traces: Vec<Trace> = contents.map(|c| Trace::bytes(&c.revision)).collect();
            traces.push(Trace::id(&object.object_id));
            if by_name {
                traces.extend(names.iter().map(|name| Trace::name(name)));
            }
            let mut others = self.state.objects.with_any(&traces);
            others.find_map(|(rid, other)| {
                let holds = || {
                    (!object.object_id.is_empty() && other.object_id == object.object_id)
                        || other.states.values().any(|state| {
                            state.content.as_ref().is_some_and(|content| {
                                !content.delete
                                    && (holds_revision(object, &content.revision)
                                        || (by_name && names.contains(&file_name(&content.path))))
                            })
                        })
                };
                (other.domain != object.domain && holds()).then_some(*rid)
            })
        };
        find(false).or_else(|| object.local.as_ref().and_then(|_| find(true)))
    }

    /// Whether uploading `rid`'s file could show it to someone who doesn't
    /// read the object it moved to. True when this device can't tell.
    fn copy_reaches_more(&self, rid: &Id) -> bool {
        let domain = self.object_domain(rid);
        match self.became(rid) {
            _ if self.remote.is_none() => true,
            Some(now) if now != *rid => self.reaches_more(self.object_domain(&now), domain),
            _ => domain.is_none() && !self.state.restricted.is_empty(),
        }
    }

    /// Whether this device knows a file of any domain but the workspace's,
    /// so that text could come from a narrower one.
    pub(super) fn knows_restricted(&self) -> bool {
        #[cfg(feature = "test-hooks")]
        if self.leaves_copies {
            return false;
        }
        self.state.objects.any_restricted()
    }

    /// Whether `rid` moved to a domain fewer people read while someone's
    /// edit kept it here too (§16). What its file takes on from now on
    /// belongs to the object it became.
    pub(super) fn parted(&self, rid: &Id) -> bool {
        self.became(rid).is_some_and(|now| {
            now != *rid && self.reaches_more(self.object_domain(&now), self.object_domain(rid))
        })
    }

    /// Whether `found`, on its way to `to` as `rid` or as a new object,
    /// holds what this device last knew in a domain fewer people read.
    /// Returns that domain.
    pub(super) fn left_narrower(
        &self,
        rid: Option<&Id>,
        found: &Found,
        to: Option<Id>,
    ) -> Option<Option<Id>> {
        let listed = self.known_narrower(found.file.file_id, to);
        if listed.is_none() && !self.knows_restricted() {
            return None;
        }
        let path = &found.file.relative_path;
        let mut known: BTreeMap<Option<Id>, bool> = BTreeMap::new();
        let mut narrower = |from: Option<Id>| {
            *known
                .entry(from)
                .or_insert_with(|| self.reaches_more(from, to))
        };
        let speaks = says_something(found);
        let holds = |object: &Object| speaks && holds_revision(object, &found.revision);
        // Bytes that everyone who reads `to` could read already.
        let bytes = [Trace::bytes(&found.revision)];
        let public = self.state.objects.with_any(&bytes).any(|(id, object)| {
            speaks
                && had_version(object, &found.revision)
                && !narrower(object.domain)
                && self.became(id) == Some(*id)
        });
        if public {
            return None;
        }
        if listed.is_some() {
            return Some(listed);
        }
        // A copy of a file that waits for your answer waits too.
        if let Some(from) = self.like_a_waiting_file(rid, found, speaks, &mut narrower) {
            return Some(Some(from));
        }
        if let Some(rid) = rid.filter(|rid| self.parted(rid)) {
            return self.became(rid).map(|now| self.object_domain(&now));
        }
        let [bytes] = bytes;
        let traces = [bytes, Trace::id(&found.text_id), Trace::path(path)];
        self.state
            .objects
            .with_any(&traces)
            .find_map(|(id, object)| {
                if Some(id) == rid {
                    return None;
                }
                let same_id = !found.object_id.is_empty() && object.object_id == found.object_id;
                // Only its text says so: a file attached to a chat.
                let same_text_id = found.object_id.is_empty()
                    && !found.text_id.is_empty()
                    && object.object_id == found.text_id;
                let same_bytes = holds(object);
                let left = rid.is_none()
                    && last_path(object).is_some_and(|(at, _)| fold(at) == fold(path));
                if !(same_id || same_text_id || same_bytes || left) {
                    return None;
                }
                let now = self.became(id)?;
                let from = self.object_domain(&now);
                if !narrower(from) {
                    return None;
                }
                // A copy you make while the original stays is yours to share.
                let gone = || {
                    let original = self.state.objects.get(&now);
                    let local = original.and_then(|object| object.local.as_ref());
                    local.is_none_or(|local| {
                        !matches!(super::stat(&self.engine, &local.path), Ok(Some(_)))
                    })
                };
                if now == *id {
                    let ties = same_id || same_text_id || same_bytes;
                    return (ties && gone()).then_some(from);
                }
                let was_there = || {
                    let mut states = object.states.values().filter_map(|s| s.content.as_ref());
                    states.any(|content| !content.delete && fold(&content.path) == fold(path))
                };
                let ties = same_id
                    || (same_text_id && gone())
                    || (same_bytes && was_there())
                    || (left && !self.used_since(id, path, to));
                ties.then_some(from)
            })
    }

    /// The narrower domain that text in `found` came from, when another file
    /// that waits for your answer at this look has its bytes or its ID.
    fn like_a_waiting_file(
        &self,
        rid: Option<&Id>,
        found: &Found,
        speaks: bool,
        narrower: &mut impl FnMut(Option<Id>) -> bool,
    ) -> Option<Id> {
        let bytes = speaks.then(|| Trace::bytes(&found.revision));
        let id = (!found.text_id.is_empty()).then(|| Trace::id(&found.text_id));
        let traces = bytes.into_iter().chain(id);
        let files = traces.filter_map(|trace| self.waiting_now.get(&trace));
        let mut files = files.flatten().filter(|(other, _)| Some(other) != rid);
        files.find_map(|(_, from)| narrower(Some(*from)).then_some(*from))
    }

    /// Remembers what `found`, the file of `rid`, looks like while it waits
    /// for your answer. Its text came from one of `domains`.
    pub(super) fn waits_now(&mut self, rid: Id, found: &Found, domains: &[Id]) {
        let from = domains.iter().map(|domain| (rid, *domain));
        let mut traces = vec![Trace::bytes(&found.revision)];
        if !found.text_id.is_empty() {
            traces.push(Trace::id(&found.text_id));
        }
        for trace in traces {
            self.waiting_now
                .entry(trace)
                .or_default()
                .extend(from.clone());
        }
    }

    /// Whether everyone who reads `to` has a file with `revision`.
    pub(super) fn synced_for(&self, revision: &Digest, to: Option<Id>) -> bool {
        let bytes = [Trace::bytes(revision)];
        self.state.objects.with_any(&bytes).any(|(id, object)| {
            had_version(object, revision)
                && !self.reaches_more(object.domain, to)
                && self.became(id) == Some(*id)
        })
    }

    /// Whether another object of `to` sat at `path` after `rid` moved away
    /// from it, so what is there now has nothing to do with `rid`.
    fn used_since(&self, rid: &Id, path: &str, to: Option<Id>) -> bool {
        let seq = |state: &StateInfo| state.seq.unwrap_or(u64::MAX);
        let object = &self.state.objects[rid];
        let moved = object
            .states
            .values()
            .filter(|state| state.content.as_ref().is_some_and(|c| c.delete))
            .map(seq)
            .max();
        let at = [Trace::path(path)];
        self.state.objects.with_any(&at).any(|(id, other)| {
            id != rid
                && other.domain == to
                && other.states.values().any(|state| {
                    Some(seq(state)) > moved
                        && state
                            .content
                            .as_ref()
                            .is_some_and(|c| !c.delete && fold(&c.path) == fold(path))
                })
        })
    }

    /// What [`Self::clear`] asks. Returns whether the file waits for you now.
    pub(super) fn holds_back(
        &mut self,
        rid: Option<Id>,
        found: &Found,
        to: Option<Id>,
    ) -> Result<bool, SyncError> {
        if let Some(left) = self.left_here(&found.file.relative_path) {
            self.skipped_now.push(left);
            return Ok(true);
        }
        let path = &found.file.relative_path;
        self.engine.follow_waiting(path).map_err(core)?;
        let copy = rid.is_some_and(|rid| self.is_left_copy(&rid));
        let gains = self.gains(rid.as_ref(), path, Some(found), to);
        if !copy && gains.is_empty() {
            return Ok(false);
        }
        let rid = match rid {
            Some(rid) => {
                self.hold_mapped(rid, found)?;
                rid
            }
            None => self.hold_unmapped(found, to)?,
        };
        if !copy
            && gains.only_unread()
            && let Some(held) = self.state.held.get_mut(&rid)
        {
            held.unread = true;
        }
        Ok(true)
    }

    /// Holds `found`, the file of `rid`, for your choice.
    pub(super) fn hold_mapped(&mut self, rid: Id, found: &Found) -> Result<(), SyncError> {
        // The document of a note that stays here keeps its synced text for
        // your choice, and the editor shows the file.
        if self.in_text_mode(&rid) && self.parted(&rid) {
            self.end_text(rid)?;
        } else {
            self.leave_document(rid);
        }
        self.hold_copy(rid, found);
        Ok(())
    }

    /// The restricted domains a file may have left since the last look
    /// without a file ID to tell where it went: a file of theirs, or one
    /// that waits outside, is gone from its place or was replaced there.
    pub(super) fn strays(&self, listing: &SyncedListing) -> Strays {
        let mut strays = Strays::default();
        if !self.needs_file_ids() {
            return strays;
        }
        let files: BTreeMap<&str, &SyncedFile> = listing
            .files
            .iter()
            .map(|file| (file.relative_path.as_str(), file))
            .collect();
        let ids: BTreeSet<_> = listing.files.iter().filter_map(|f| f.file_id).collect();
        let renumbered = std::cell::LazyCell::new(|| self.renumbered(&listing.files));
        let mut look = |local: &Local, domains: &BTreeSet<Id>| {
            let stays = files.get(local.path.as_str()).is_some_and(|file| {
                (file.size, file.modified_ns) == (local.size, local.modified_ns)
            });
            if stays {
                return;
            }
            let known = local.file_id.filter(|_| !*renumbered);
            if known.is_some_and(|id| ids.contains(&id)) {
                return;
            }
            strays.gone.extend(domains);
            if known.is_none() {
                strays.unknown.extend(domains);
            }
        };
        // The listing leaves the markers out.
        let markers = self.marker_objects();
        let mut restricted = self.state.objects.restricted();
        restricted.retain(|rid| !markers.contains(rid));
        let object = |rid: &Id| self.state.objects.get(rid);
        let mut all = BTreeSet::new();
        for rid in &restricted {
            let Some(domain) = object(rid).and_then(|o| o.domain) else {
                continue;
            };
            all.insert(domain);
            let own = BTreeSet::from([domain]);
            let local = object(rid).and_then(|o| o.local.as_ref());
            for local in local.into_iter().chain(self.state.crossing.get(rid)) {
                look(local, &own);
            }
        }
        // What a copy holds came from one of them.
        for rid in self.state.held.iter().filter(|(_, h)| h.copy).map(|h| h.0) {
            if let Some(local) = object(rid).and_then(|o| o.local.as_ref()) {
                look(local, &all);
            }
        }
        strays
    }

    /// Whether sync has to know which file is which: once a restricted file
    /// could leave its folder, or one waits outside.
    pub(super) fn needs_file_ids(&self) -> bool {
        self.state.objects.any_restricted()
            || !self.state.crossing.is_empty()
            || self.state.held.values().any(|held| held.copy)
            || !self.state.file_ids.is_empty()
    }

    /// Keeps the file ID of each file in a restricted domain, and of each
    /// that waits outside one, as it is now: an app that saves by replacing
    /// the file gives it a new one, and a file that leaves later is known
    /// by it, unless that ID is another path's now, where the file went. A
    /// held version that moved is followed the same way.
    ///
    /// Returns the restricted objects whose file was replaced since the last
    /// look, so that no file ID says whether the one that was there left.
    pub(super) fn follow_files(&mut self, listing: &SyncedListing) -> BTreeSet<Id> {
        let mut replaced = BTreeSet::new();
        if self.state.held.is_empty()
            && self.state.crossing.is_empty()
            && !self.state.objects.any_restricted()
        {
            return replaced;
        }
        let files: BTreeMap<&str, &SyncedFile> = listing
            .files
            .iter()
            .map(|file| (file.relative_path.as_str(), file))
            .collect();
        let ids: BTreeSet<_> = listing.files.iter().filter_map(|f| f.file_id).collect();
        let changed = |local: &Local| {
            files.get(local.path.as_str()).is_some_and(|file| {
                (file.size, file.modified_ns) != (local.size, local.modified_ns)
            })
        };
        // A file whose ID an earlier look couldn't tell takes it too.
        let now = |local: &Local| {
            let file = files.get(local.path.as_str())?;
            (local.file_id.is_none()
                || (changed(local) && local.file_id.is_none_or(|id| !ids.contains(&id))))
            .then_some(file.file_id)
        };
        let held = &self.state.held;
        let mut inside = self.state.objects.restricted();
        inside.extend(held.iter().filter(|(_, h)| h.copy).map(|(rid, _)| *rid));
        for rid in inside {
            let local = self.state.objects.get(&rid).and_then(|o| o.local.as_ref());
            let Some(id) = local.and_then(now) else {
                continue;
            };
            let waits = self.state.crossing.get(&rid);
            let waits_there = waits.is_some_and(|at| {
                files.contains_key(at.path.as_str())
                    || at.file_id.is_some_and(|id| ids.contains(&id))
            });
            if local.is_some_and(changed)
                && self.object_domain(&rid).is_some()
                && !held.contains_key(&rid)
                && !waits_there
            {
                replaced.insert(rid);
            }
            // While a file waits outside, its ID is the one that left.
            if waits.is_none()
                && let Some(object) = self.state.objects.get_mut(&rid)
                && let Some(local) = object.local.as_mut()
            {
                local.file_id = id;
                // A copy without an ID is known by its size and times, so
                // an edit of it isn't another file each time.
                if id.is_none()
                    && held.get(&rid).is_some_and(|held| held.copy)
                    && let Some(file) = files.get(local.path.as_str())
                {
                    (local.size, local.modified_ns) = (file.size, file.modified_ns);
                }
            }
        }
        for local in self.state.crossing.values_mut() {
            if let Some(id) = now(local) {
                local.file_id = id;
            }
        }
        // A held version you moved is held where it is now, so a choice
        // doesn't put it back at its old place.
        let mut moved = Vec::new();
        for (rid, held) in &self.state.held {
            let local = self.state.objects.get(rid).and_then(|o| o.local.as_ref());
            let Some(local) = local.filter(|local| {
                !held.copy && local.file_id.is_some() && !files.contains_key(local.path.as_str())
            }) else {
                continue;
            };
            let now = listing.files.iter().find(|file| {
                file.file_id == local.file_id && self.rid_at(&file.relative_path).is_none()
            });
            moved.extend(now.map(|file| (*rid, file.relative_path.clone())));
        }
        for (rid, path) in moved {
            if let Some(local) = self
                .state
                .objects
                .get_mut(&rid)
                .and_then(|o| o.local.as_mut())
            {
                local.path.clone_from(&path);
            }
            if let Some(held) = self.state.held.get_mut(&rid) {
                held.path = path;
            }
        }
        replaced
    }

    /// Takes the copies out of `listing` before anything in it uploads:
    /// one that holds a version sync already carried goes to the trash, and
    /// any other one waits for your choice. Returns those whose file it
    /// didn't find.
    pub(super) fn set_copies_aside(
        &mut self,
        listing: &mut SyncedListing,
    ) -> Result<Vec<Id>, SyncError> {
        let mut missing = Vec::new();
        let deleted = |object: &Object| {
            let mut contents = object.states.values().filter_map(|s| s.content.as_ref());
            object.local.is_some() && contents.any(|content| content.delete)
        };
        let held = &self.state.held;
        let objects = self.state.objects.iter();
        let rids: Vec<Id> = objects
            .filter(|(rid, object)| deleted(object) || held.contains_key(rid))
            .map(|(rid, _)| *rid)
            .collect();
        for rid in rids {
            // A file whose note's new place is on its way goes there with
            // what you typed.
            if !self.is_left_copy(&rid) || self.state.deferred_moves.contains_key(&rid) {
                continue;
            }
            if self.in_text_mode(&rid)
                && (self.signed_away(&rid).is_some() || self.parted(&rid))
                && let Err(error) = self.end_text(rid)
            {
                tracing::warn!(%error, "a left copy stays in text mode");
            }
            let Some(local) = self.state.objects[&rid].local.clone() else {
                self.end_hold(&rid);
                continue;
            };
            let mut path = local.path.clone();
            let mut waits = self.state.held.contains_key(&rid);
            let there = matches!(super::stat(&self.engine, &path), Ok(Some(_)));
            // The copy is where its file ID is, also when its old place gives
            // no answer. A new file there waits too, and the gate holds the
            // one with the ID.
            let follows = local.file_id.filter(|_| !there).and_then(|id| {
                let mut files = listing.files.iter();
                let file = files.find(|file| {
                    file.file_id == Some(id) && self.rid_at(&file.relative_path).is_none()
                });
                file.map(|file| file.relative_path.clone())
            });
            // Another object's file now: nothing here is this one's.
            let taken = |(other, o): (&Id, &Object)| {
                *other != rid && o.local.as_ref().is_some_and(|l| l.path == local.path)
            };
            if follows.is_none() && self.state.objects.iter().any(taken) {
                self.waited_until_gone(&rid)?;
                self.forget_copy(&rid, Gone::by_sync());
                continue;
            }
            if follows.is_some() || !there {
                // You moved the copy, or took it away. Without an ID its
                // bytes tell.
                let moved = follows.or_else(|| {
                    let mut files = listing.files.iter();
                    let moved = files.find(|file| {
                        self.rid_at(&file.relative_path).is_none()
                            && (local.file_id.is_none() || file.file_id.is_none())
                            && file.size > 0
                            && file.size == local.size
                            && self
                                .found_on_disk(&file.relative_path)
                                .is_ok_and(|found| found.revision == local.revision)
                    });
                    moved.map(|file| file.relative_path.clone())
                });
                let Some(moved) = moved else {
                    // It's gone only when the system says so.
                    if matches!(super::stat(&self.engine, &path), Ok(None)) {
                        missing.push(rid);
                    }
                    continue;
                };
                path = moved;
                waits = true;
            }
            let Ok(found) = self.found_on_disk(&path) else {
                listing.files.retain(|file| file.relative_path != path);
                // Its ID says it's here, so the question goes along.
                if path != local.path {
                    if let Some(object) = self.state.objects.get_mut(&rid)
                        && let Some(local) = object.local.as_mut()
                    {
                        local.path.clone_from(&path);
                    }
                    if let Some(held) = self.state.held.get_mut(&rid) {
                        held.path = path;
                    }
                }
                continue;
            };
            // The copy of a note that is gone since may be the last one.
            let stands = self.became(&rid).is_some_and(|now| {
                now != rid
                    && (self.state.objects[&now].local.is_some()
                        || self.live_contents(&now).iter().any(|(_, c)| !c.delete))
            });
            if !waits && stands && holds_revision(&self.state.objects[&rid], &found.revision) {
                match self.engine.delete_synced(&path, &found.revision.to_hex()) {
                    Ok(()) => {
                        self.forget_copy(&rid, Gone::by_sync());
                        listing.files.retain(|file| file.relative_path != path);
                        continue;
                    }
                    Err(error) => tracing::warn!(%error, "a left copy couldn't go to the trash"),
                }
            }
            if waits || self.copy_reaches_more(&rid) || (!stands && self.knows_restricted()) {
                let held = self.state.held.get(&rid);
                if held.is_none_or(|held| held.path != path) {
                    self.hold_copy(rid, &found);
                } else {
                    // It goes on waiting as what it is now.
                    self.waited_until_replaced(&rid, &found)?;
                    if let Some(object) = self.state.objects.get_mut(&rid) {
                        object.local = Some(found.local());
                    }
                }
                let roots = self.state.roots.iter().map(|root| root.domain);
                let domains: Vec<Id> = roots.collect();
                self.waits_now(rid, &found, &domains);
                listing.files.retain(|file| file.relative_path != path);
            }
        }
        Ok(missing)
    }

    /// Holds `found` as `rid`'s left copy for your choice.
    pub(super) fn hold_copy(&mut self, rid: Id, found: &Found) {
        let unread = self.state.held.get(&rid).is_some_and(|held| held.unread);
        self.end_hold(&rid);
        if let Some(object) = self.state.objects.get_mut(&rid) {
            object.local = Some(found.local());
        }
        self.hold_file(rid, found.local());
        if let Some(held) = self.state.held.get_mut(&rid) {
            held.copy = true;
            held.unread = unread;
        }
    }

    /// Lets go of `rid`'s copy, which left its place.
    pub(super) fn forget_copy(&mut self, rid: &Id, _: Gone) {
        self.end_hold(rid);
        let away = self.signed_away(rid);
        match self.state.objects.get_mut(rid) {
            Some(object) if away.is_some() => {
                object.local = None;
                object.base = away;
            }
            // The object stands, and its file is gone or changed.
            Some(object) if !object.states.is_empty() => {}
            _ => {
                self.state.objects.remove(rid);
            }
        }
    }

    /// Holds a file no object maps, under an object of its own that nothing
    /// was signed for, and returns that object.
    pub(super) fn hold_unmapped(
        &mut self,
        found: &Found,
        domain: Option<Id>,
    ) -> Result<Id, SyncError> {
        let rid = random(Id::random())?;
        self.state.objects.insert(
            rid,
            Object {
                object_id: found.object_id.clone(),
                domain,
                ..Object::default()
            },
        );
        self.hold_copy(rid, found);
        Ok(rid)
    }

    /// Every live version, or none when the workspace has no restricted
    /// folder, so no file can look like one's.
    pub(super) fn live_versions(&self) -> LiveVersions {
        let mut live = LiveVersions::default();
        if !self.state.objects.any_restricted() {
            return live;
        }
        for (rid, object) in self.state.objects.iter() {
            for (_, content) in self.live_contents(rid) {
                if !content.delete {
                    live.add(*rid, object.domain, &content);
                }
            }
        }
        live
    }

    /// Holds a file found with no journal when it looks like one that moved
    /// to a domain fewer people read: by its bytes or its frontmatter ID,
    /// and also by its name when `by_name`, for a file no object matched.
    /// Without the journal the device can't tell a copy from a new file.
    /// Returns whether it did.
    pub(super) fn hold_lookalike(
        &mut self,
        found: &Found,
        live: &LiveVersions,
        by_name: bool,
    ) -> Result<bool, SyncError> {
        let alike = self.looks_alike(found, live, by_name);
        if alike {
            let domain = domain_of(&found.file.relative_path, &self.state.roots);
            self.hold_unmapped(found, domain)?;
        }
        Ok(alike)
    }

    fn looks_alike(&self, found: &Found, live: &LiveVersions, by_name: bool) -> bool {
        let path = &found.file.relative_path;
        let domain = domain_of(path, &self.state.roots);
        let mut traces = Vec::new();
        if says_something(found) {
            traces.push(Trace::bytes(&found.revision));
        }
        if !found.text_id.is_empty() {
            traces.push(Trace::id(&found.text_id));
        }
        if live.holds(&Trace::path(path), domain) || traces.iter().any(|t| live.holds(t, domain)) {
            return false;
        }
        if by_name {
            traces.push(Trace::name(&file_name(path)));
        }
        let alike = traces.iter().any(|trace| {
            live.elsewhere(trace, domain).any(|(rid, of)| {
                self.reaches_more(of, domain) && !self.marker_objects().contains(&rid)
            })
        });
        alike || (by_name && self.left_narrower(None, found, domain).is_some())
    }

    /// Resolves a left copy: to the trash, or uploaded as a file of its own
    /// that everyone who reads its folder can read.
    pub(super) fn resolve_copy(&mut self, rid: Id, choice: HeldChoice) -> Result<(), SyncError> {
        let path = self.state.held[&rid].path.clone();
        self.answer_kept_file(&rid, &path, choice)?;
        if self.signed_away(&rid).is_none() && !self.state.objects[&rid].states.is_empty() {
            return self.resolve_standing(rid, &path, choice);
        }
        match choice {
            HeldChoice::KeepBoth => {
                return Err(SyncError::Invalid("a copy has no version to keep".into()));
            }
            HeldChoice::KeepLive => {
                if let Some(revision) = self.engine.hash_synced(&path).map_err(core)? {
                    self.engine.delete_synced(&path, &revision).map_err(core)?;
                } else {
                    // You moved it meanwhile: the next look finds where.
                    return self.save();
                }
                self.forget_copy(&rid, Gone::by_your_answer());
            }
            HeldChoice::KeepMine => {
                let mut found = self.found_on_disk(&path)?;
                if !found.object_id.is_empty()
                    && let Some(bytes) = &found.bytes
                {
                    let own = new_identity(&path, bytes)?;
                    self.engine
                        .write_synced(
                            &path,
                            &own,
                            &local_core::SyncedExpect::Revision(found.revision.to_hex()),
                        )
                        .map_err(core)?;
                    found = self.found_on_disk(&path)?;
                }
                self.forget_copy(&rid, Gone::by_your_answer());
                let domain = domain_of(&path, &self.state.roots);
                let new = random(Id::random())?;
                self.state.objects.insert(
                    new,
                    Object {
                        object_id: found.object_id.clone(),
                        domain,
                        ..Object::default()
                    },
                );
                let cleared = Cleared::by_your_answer(&found, domain);
                self.in_domain(domain, |sync| sync.sign_file(new, cleared, Vec::new()))?;
            }
        }
        self.save()
    }

    /// Resolves a held file whose object still stands: its bytes go out as
    /// the object's next version, or go to the trash. An object that moved
    /// away goes with them, and any other one gets its synced version back.
    fn resolve_standing(
        &mut self,
        rid: Id,
        path: &str,
        choice: HeldChoice,
    ) -> Result<(), SyncError> {
        let domain = self.object_domain(&rid);
        let parted = self.parted(&rid);
        let covers = |sync: &Self| {
            let covers = sync.delete_covers(&rid);
            if parted || covers.is_empty() {
                let view = sync.live_ops(&rid).into_iter().collect();
                return sync.covers_of(&rid, &view);
            }
            covers
        };
        match choice {
            HeldChoice::KeepBoth => {
                return Err(SyncError::Invalid("a copy has no version to keep".into()));
            }
            HeldChoice::KeepMine => {
                let found = self.found_on_disk(path)?;
                self.end_hold(&rid);
                // You moved the file to another domain while it waited, so
                // your answer is about that one's readers.
                let to = domain_of(path, &self.state.roots);
                if to != domain && !self.awaits_move(&rid) && !self.stayed(path, to) {
                    let gains = self.gains(Some(&rid), path, Some(&found), to);
                    self.confirmed_moves
                        .insert(rid, gains.questions().collect());
                    if let Some(object) = self.state.objects.get_mut(&rid) {
                        object.local = Some(unread(found.local()));
                    }
                    self.finding.walk_again();
                    return self.save();
                }
                let cleared = Cleared::by_your_answer(&found, domain);
                self.in_domain(domain, |sync| {
                    let covers = covers(sync);
                    sync.sign_file(rid, cleared, covers)
                })?;
                if self.in_text_mode(&rid) {
                    self.end_text(rid)?;
                }
            }
            HeldChoice::KeepLive => {
                if let Some(revision) = self.engine.hash_synced(path).map_err(core)? {
                    self.engine.delete_synced(path, &revision).map_err(core)?;
                } else {
                    return self.save();
                }
                self.end_hold(&rid);
                if let Some(object) = self.state.objects.get_mut(&rid) {
                    object.local = None;
                }
                if parted {
                    self.in_domain(domain, |sync| {
                        let covers = covers(sync);
                        sync.sign_delete(rid, covers, Gone::by_your_answer())
                    })?;
                } else {
                    self.take_live(rid)?;
                }
            }
        }
        self.save()
    }
}

impl WorkspaceSync {
    /// Whether a file of `domain` was at `path`, so the file there never
    /// left: only its synced version moved.
    fn stayed(&self, path: &str, domain: Option<Id>) -> bool {
        let trace = [Trace::path(path)];
        let mut there = self.state.objects.with_any(&trace);
        there.any(|(_, object)| {
            object.domain == domain
                && last_path(object).is_some_and(|(at, _)| fold(at) == fold(path))
        })
    }

    /// Gives `rid`, whose own file is out of the way, its synced version: a
    /// note's from its document, and any other one with the next round, as
    /// the file took the place of the version this device had.
    fn take_live(&mut self, rid: Id) -> Result<(), SyncError> {
        let live = self.live_contents(&rid);
        if live
            .iter()
            .any(|(_, content)| content.text.is_some() || content.delete)
        {
            let domain = self.object_domain(&rid);
            return self.in_domain(domain, |sync| sync.adopt_live(rid, &live));
        }
        if let Some(object) = self.state.objects.get_mut(&rid) {
            object.base = None;
        }
        self.state.wanted.insert(rid);
        Ok(())
    }

    /// Writes the synced version over `rid`'s file at `path`, which goes to
    /// the trash first when this device has to download that version again.
    pub(super) fn go_live(&mut self, rid: Id, path: &str) -> Result<(), SyncError> {
        let live = self.live_contents(&rid);
        let missing = live.first().is_some_and(|(key, content)| {
            !content.delete && self.state_body(&rid, key, &Bodies::new()).is_err()
        });
        if !missing {
            return self.adopt_live(rid, &live);
        }
        if let Some(revision) = self.engine.hash_synced(path).map_err(core)? {
            self.engine.delete_synced(path, &revision).map_err(core)?;
        }
        if let Some(object) = self.state.objects.get_mut(&rid) {
            object.local = None;
        }
        self.take_live(rid)
    }

    /// Downloads the synced versions this device misses and writes them.
    /// One that fails waits for the next round.
    pub(super) async fn fetch_wanted(&mut self, service: &mut SyncService) {
        for rid in self.state.wanted.clone() {
            let waits = self.state.objects.get(&rid).is_some_and(|object| {
                object.local.is_none() && !self.state.held.contains_key(&rid)
            });
            if waits && let Err(error) = self.fetch_version(service, rid).await {
                tracing::warn!(%error, "a synced version didn't download");
                continue;
            }
            self.state.wanted.remove(&rid);
        }
    }

    async fn fetch_version(&mut self, service: &mut SyncService, rid: Id) -> Result<(), SyncError> {
        let domain = self.object_domain(&rid);
        let mut contents = Bodies::new();
        for (key, content) in self.live_contents(&rid) {
            if content.delete || content.text.is_some() {
                continue;
            }
            let of = self.domain_id(domain);
            let found = service
                .client()
                .chain_position(self.state.workspace, of, key.device, key.counter)
                .await?;
            let Some(EntryRecord::Operation(op)) = found.map(|entry| entry.record) else {
                continue;
            };
            if self.state.objects[&rid].states[&key].digest != op.digest() {
                return Err(SyncError::Check("sync_chain_forked"));
            }
            let payload = self.in_domain(domain, |sync| sync.open_outgoing(&op))?;
            if let PayloadKind::File {
                revision,
                content: Content::Blob(blob),
                ..
            } = &payload.kind
            {
                let downloads = self.journal.downloads()?;
                self.progress.add_download_queue(1, blob.ciphertext_length);
                let workspace = self.state.workspace;
                let blob_id = blob.blob;
                let progress = &mut self.progress;
                let path = service
                    .client()
                    .download_blob_progress(
                        workspace,
                        blob,
                        Some(revision),
                        &downloads,
                        |offset, chunk| {
                            progress.note_download_blob_chunk(blob_id, offset, chunk);
                        },
                    )
                    .await?;
                self.progress.note_download_file_done();
                contents.insert(*revision, Body::File(path));
            }
            carried(&payload, &mut contents, &self.blob_wrap);
        }
        self.in_domain(domain, |sync| sync.settle(rid, &contents))
    }
}

/// The live versions of a workspace's objects, by what a file can have in
/// common with one.
#[derive(Default)]
pub(super) struct LiveVersions(HashMap<Trace, BTreeSet<(Option<Id>, Id)>>);

impl LiveVersions {
    fn add(&mut self, rid: Id, domain: Option<Id>, content: &Carried) {
        let mut traces = vec![
            Trace::bytes(&content.revision),
            Trace::path(&content.path),
            Trace::name(&file_name(&content.path)),
        ];
        if !content.object_id.is_empty() {
            traces.push(Trace::id(&content.object_id));
        }
        for trace in traces {
            self.0.entry(trace).or_default().insert((domain, rid));
        }
    }

    /// Whether a version of `domain` has `trace`.
    fn holds(&self, trace: &Trace, domain: Option<Id>) -> bool {
        let versions = self.0.get(trace);
        versions.is_some_and(|versions| versions.iter().any(|(of, _)| *of == domain))
    }

    /// The objects of other domains with a version that has `trace`.
    fn elsewhere(
        &self,
        trace: &Trace,
        domain: Option<Id>,
    ) -> impl Iterator<Item = (Id, Option<Id>)> {
        let versions = self.0.get(trace).into_iter().flatten();
        versions
            .filter(move |(of, _)| *of != domain)
            .map(|(of, rid)| (*rid, *of))
    }
}

/// The delete of `object` that no other state covers.
fn standing_delete(object: &Object) -> Option<&Carried> {
    let covered = |key: &OpKey| {
        object.states.iter().any(|(other, state)| {
            let mut covers = state.covers.iter();
            other != key && covers.any(|c| c.device == key.device && c.counter >= key.counter)
        })
    };
    let deletes = object.states.iter().filter_map(|(key, state)| {
        let content = state.content.as_ref()?;
        (content.delete && !covered(key)).then_some(content)
    });
    deletes.max_by_key(|content| content.moved.is_some())
}

/// Where `object`'s file last sat, with the sequence of the state that says
/// so.
fn last_path(object: &Object) -> Option<(&str, u64)> {
    object
        .states
        .iter()
        .filter_map(|(key, state)| {
            let content = state.content.as_ref().filter(|content| !content.delete)?;
            Some((key.counter, state.seq.unwrap_or(u64::MAX), content))
        })
        .max_by_key(|(counter, seq, _)| (*seq, *counter))
        .map(|(_, seq, content)| (content.path.as_str(), seq))
}

/// The last part of `path`, folded.
pub(super) fn file_name(path: &str) -> String {
    fold(path.rsplit('/').next().unwrap_or(path))
}

/// Whether `found` holds a letter or a digit. Empty files, and new notes
/// with only a heading mark, are alike without coming from each other.
fn says_something(found: &Found) -> bool {
    let speaks = |bytes: &Vec<u8>| {
        bytes
            .iter()
            .any(|byte| byte.is_ascii_alphanumeric() || !byte.is_ascii())
    };
    found.file.size > 0 && found.bytes.as_ref().is_none_or(speaks)
}

/// Whether sync carried the bytes of `revision` as a version of `object`. A
/// delete also names the file that was there, whose bytes may never have
/// gone out.
fn had_version(object: &Object, revision: &Digest) -> bool {
    let mut contents = object.states.values().filter_map(|s| s.content.as_ref());
    contents.any(|content| !content.delete && content.revision == *revision)
}

/// Whether `revision` is one that a state of `object` named: a version of
/// it, or the file that a delete took away.
fn holds_revision(object: &Object, revision: &Digest) -> bool {
    object
        .states
        .values()
        .filter_map(|state| state.content.as_ref())
        .any(|content| content.revision == *revision)
}

/// The scans the index replaced, for a test to compare with.
#[cfg(feature = "test-hooks")]
impl WorkspaceSync {
    /// Asks for each file here, on its way to each domain, whether it left a
    /// narrower one, with the index and by reading every object, and what
    /// each object became. Returns how many files had left one.
    ///
    /// # Panics
    ///
    /// When the two answers differ.
    pub fn compare_traces(&mut self) -> usize {
        let paths: Vec<String> = self.engine.synced_listing().map_or_else(
            |_| Vec::new(),
            |listing| listing.files.into_iter().map(|f| f.relative_path).collect(),
        );
        let files: Vec<Found> = paths
            .iter()
            .filter_map(|path| self.found_on_disk(path).ok())
            .collect();
        let targets: BTreeSet<Option<Id>> = self
            .state
            .roots
            .iter()
            .map(|root| Some(root.domain))
            .chain([None])
            .collect();
        let live = self.live_versions();
        let ask = |sync: &Self| {
            let mut answers = Vec::new();
            for found in &files {
                let rid = sync.rid_at(&found.file.relative_path);
                for to in &targets {
                    answers.push(sync.left_narrower(None, found, *to));
                    answers.push(sync.left_narrower(rid.as_ref(), found, *to));
                }
            }
            for found in &files {
                for by_name in [false, true] {
                    let alike = match sync.state.objects.scans() {
                        true => sync.looks_alike_by_scan(found, by_name),
                        false => sync.looks_alike(found, &live, by_name),
                    };
                    answers.push(alike.then_some(None));
                }
            }
            let rids = sync.state.objects.keys();
            let became: Vec<Option<Id>> = rids.map(|rid| sync.became(rid)).collect();
            (answers, became)
        };
        let indexed = ask(self);
        self.state.objects.scan_traces(true);
        let scanned = ask(self);
        self.state.objects.scan_traces(false);
        assert_eq!(indexed, scanned, "the index and the scan agree");
        indexed.0.iter().flatten().count()
    }

    fn looks_alike_by_scan(&self, found: &Found, by_name: bool) -> bool {
        let path = &found.file.relative_path;
        let domain = domain_of(path, &self.state.roots);
        if !self.knows_restricted() {
            return false;
        }
        let live: Vec<(Id, Option<Id>, Carried)> = self
            .state
            .objects
            .iter()
            .flat_map(|(rid, object)| {
                let contents = self.live_contents(rid).into_iter();
                contents.map(|(_, content)| (*rid, object.domain, content))
            })
            .filter(|(_, _, content)| !content.delete)
            .collect();
        let speaks = says_something(found);
        let same = |content: &Carried| {
            (speaks && content.revision == found.revision)
                || (!found.text_id.is_empty() && content.object_id == found.text_id)
        };
        let known = live.iter().any(|(_, of, content)| {
            *of == domain && (same(content) || fold(&content.path) == fold(path))
        });
        if known {
            return false;
        }
        let markers = self.marker_objects();
        let alike = live.iter().any(|(rid, of, content)| {
            *of != domain
                && !markers.contains(rid)
                && (same(content) || (by_name && file_name(&content.path) == file_name(path)))
                && self.reaches_more(*of, domain)
        });
        alike || (by_name && self.left_narrower(None, found, domain).is_some())
    }
}

//! Copies that a move between domains left behind (docs/workspace-format/
//! sync-v2.md §9). Noura 0.7.1 wrote a moved file again at its old place on
//! the device that moved it, still mapped to the source object, whose
//! readers may include people the new domain leaves out. Such a file never
//! uploads on its own: one that holds a synced version goes to the trash,
//! and any other one waits for you.

use std::collections::BTreeMap;

use local_core::{SyncedFile, SyncedListing};
use sync_protocol::matching::{domain_of, fold};
use sync_protocol::types::{Digest, Id};

use super::super::{SyncError, random};
use super::capture::Found;
use super::rebuild::{HeldChoice, new_identity};
use super::state::{Content as Carried, Object, OpKey};
use super::{WorkspaceSync, core};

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
            && (content.moved.is_some() || self.moved_to(rid).is_some()))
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

    /// The domain that holds what `rid` held, when another domain does: by
    /// the object the move named, by the frontmatter ID or the bytes, or by
    /// the file's name for a move 0.7.1 recorded without its target.
    fn moved_to(&self, rid: &Id) -> Option<Option<Id>> {
        let object = self.state.objects.get(rid)?;
        let states = || object.states.values().filter_map(|s| s.content.as_ref());
        let targets: Vec<Id> = states().filter_map(|content| content.moved).collect();
        let named = targets.iter().find_map(|t| self.state.objects.get(t));
        if let Some(target) = named {
            return Some(target.domain);
        }
        let names: Vec<String> = states()
            .filter(|content| !content.delete)
            .map(|content| file_name(&content.path))
            .collect();
        let others = || {
            self.state
                .objects
                .values()
                .filter(|other| other.domain != object.domain)
        };
        let holds = |other: &Object, by_name: bool| {
            (!object.object_id.is_empty() && other.object_id == object.object_id)
                || other.states.values().any(|state| {
                    state.content.as_ref().is_some_and(|content| {
                        !content.delete
                            && (holds_revision(object, &content.revision)
                                || (by_name && names.contains(&file_name(&content.path))))
                    })
                })
        };
        others()
            .find(|other| holds(other, false))
            .or_else(|| others().find(|other| holds(other, true)))
            .map(|other| other.domain)
    }

    /// Whether uploading `rid`'s file could show it to someone who doesn't
    /// read the object it moved to. True when this device can't tell.
    fn copy_reaches_more(&self, rid: &Id) -> bool {
        let domain = self.state.objects.get(rid).and_then(|o| o.domain);
        match self.moved_to(rid) {
            _ if self.remote.is_none() => true,
            Some(moved) => self.reaches_more(moved, domain),
            None => domain.is_none() && !self.state.restricted.is_empty(),
        }
    }

    /// Keeps the file ID of each file in a restricted domain, and of each
    /// that waits outside one, as it is now: an app that saves by replacing
    /// the file gives it a new one, and a file that leaves later is known
    /// by it. A held version that moved is followed the same way.
    pub(super) fn follow_files(&mut self, listing: &SyncedListing) {
        let files: BTreeMap<&str, &SyncedFile> = listing
            .files
            .iter()
            .map(|file| (file.relative_path.as_str(), file))
            .collect();
        let held = &self.state.held;
        let objects = self.state.objects.iter_mut();
        let inside = objects
            .filter(|(rid, object)| {
                object.domain.is_some() || held.get(rid).is_some_and(|held| held.copy)
            })
            .filter_map(|(_, object)| object.local.as_mut());
        for local in inside.chain(self.state.crossing.values_mut()) {
            if let Some(file) = files.get(local.path.as_str())
                && (file.size, file.modified_ns) != (local.size, local.modified_ns)
            {
                local.file_id = file.file_id;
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
    }

    /// Takes the copies out of `listing` before anything in it uploads:
    /// one that holds a version sync already carried goes to the trash, and
    /// any other one waits for your choice.
    pub(super) fn set_copies_aside(&mut self, listing: &mut SyncedListing) {
        let rids: Vec<Id> = self.state.objects.keys().copied().collect();
        for rid in rids {
            if !self.is_left_copy(&rid) {
                continue;
            }
            if self.in_text_mode(&rid)
                && let Err(error) = self.end_text(rid)
            {
                tracing::warn!(%error, "a left copy stays in text mode");
            }
            let Some(local) = self.state.objects[&rid].local.clone() else {
                self.end_hold(&rid);
                continue;
            };
            // Another object's file now: nothing here is this one's.
            let taken = |(other, o): (&Id, &Object)| {
                *other != rid && o.local.as_ref().is_some_and(|l| l.path == local.path)
            };
            if self.state.objects.iter().any(taken) {
                self.forget_copy(&rid);
                continue;
            }
            let mut path = local.path.clone();
            let mut waits = self.state.held.contains_key(&rid);
            if super::stat(&self.engine, &path).is_none() {
                // You moved the copy, or took it away.
                let moved = listing.files.iter().find(|file| {
                    file.file_id.is_some()
                        && file.file_id == local.file_id
                        && self.rid_at(&file.relative_path).is_none()
                });
                let Some(moved) = moved else {
                    self.forget_copy(&rid);
                    continue;
                };
                path.clone_from(&moved.relative_path);
                waits = true;
            }
            let Ok(found) = self.found_on_disk(&path) else {
                listing.files.retain(|file| file.relative_path != path);
                continue;
            };
            if !waits && holds_revision(&self.state.objects[&rid], &found.revision) {
                match self.engine.delete_synced(&path, &found.revision.to_hex()) {
                    Ok(()) => {
                        self.forget_copy(&rid);
                        listing.files.retain(|file| file.relative_path != path);
                        continue;
                    }
                    Err(error) => tracing::warn!(%error, "a left copy couldn't go to the trash"),
                }
            }
            if waits || self.copy_reaches_more(&rid) {
                let held = self.state.held.get(&rid);
                if held.is_none_or(|held| held.path != path) {
                    self.hold_copy(rid, &found);
                }
                listing.files.retain(|file| file.relative_path != path);
            }
        }
    }

    /// Holds `found` as `rid`'s left copy for your choice.
    fn hold_copy(&mut self, rid: Id, found: &Found) {
        self.end_hold(&rid);
        if let Some(object) = self.state.objects.get_mut(&rid) {
            object.local = Some(found.local());
        }
        self.hold_file(rid, found.local());
        if let Some(held) = self.state.held.get_mut(&rid) {
            held.copy = true;
        }
    }

    /// Lets go of `rid`'s copy, which left its place.
    fn forget_copy(&mut self, rid: &Id) {
        self.end_hold(rid);
        let away = self.signed_away(rid);
        match self.state.objects.get_mut(rid) {
            Some(object) if away.is_some() => {
                object.local = None;
                object.base = away;
            }
            _ => {
                self.state.objects.remove(rid);
            }
        }
    }

    /// Holds a file nothing maps when it's one that this device moved to
    /// another domain and that came back, such as from the trash. Returns
    /// whether it did.
    pub(super) fn hold_returned(&mut self, found: &Found) -> bool {
        #[cfg(feature = "test-hooks")]
        if self.leaves_copies {
            return false;
        }
        if self.state.objects.values().all(|o| o.domain.is_none()) {
            return false;
        }
        let path = &found.file.relative_path;
        let returned = self.state.objects.iter().find_map(|(rid, object)| {
            let same_id = !object.object_id.is_empty() && object.object_id == found.object_id;
            let was_there = object.states.values().any(|state| {
                let content = state.content.as_ref();
                content.is_some_and(|c| !c.delete && c.path == *path)
            });
            (object.local.is_none()
                && !self.state.held.contains_key(rid)
                && (same_id || (was_there && holds_revision(object, &found.revision)))
                && self.signed_away(rid).is_some()
                && self.moved_to(rid).is_some()
                && self.copy_reaches_more(rid))
            .then_some(*rid)
        });
        if let Some(rid) = returned {
            self.hold_copy(rid, found);
            return true;
        }
        // A file that left a domain in one capture and shows up where more
        // people read it in a later one, such as from the trash.
        let domain = domain_of(path, &self.state.roots);
        let left = self.state.objects.values().any(|object| {
            object.domain != domain
                && ((!object.object_id.is_empty() && object.object_id == found.object_id)
                    || (found.file.size > 0 && holds_revision(object, &found.revision)))
                && self.reaches_more(object.domain, domain)
                && object
                    .local
                    .as_ref()
                    .is_none_or(|local| super::stat(&self.engine, &local.path).is_none())
        });
        if left {
            self.hold_unmapped(found, domain);
        }
        left
    }

    /// Holds a file no object maps, under an object of its own that nothing
    /// was signed for.
    fn hold_unmapped(&mut self, found: &Found, domain: Option<Id>) {
        let Ok(rid) = random(Id::random()) else {
            return;
        };
        self.state.objects.insert(
            rid,
            Object {
                object_id: found.object_id.clone(),
                domain,
                ..Object::default()
            },
        );
        self.hold_copy(rid, found);
    }

    /// Every live version with its object and domain, or none when the
    /// workspace has no restricted folder, so no file can look like one's.
    pub(super) fn restricted_contents(&self) -> Vec<(Id, Option<Id>, Carried)> {
        if self.state.objects.values().all(|o| o.domain.is_none()) {
            return Vec::new();
        }
        self.state
            .objects
            .iter()
            .flat_map(|(rid, object)| {
                let contents = self.live_contents(rid).into_iter();
                contents.map(|(_, content)| (*rid, object.domain, content))
            })
            .filter(|(_, _, content)| !content.delete)
            .collect()
    }

    /// Holds a file found with no journal when it looks like one that moved
    /// to a domain fewer people read: by its bytes or its frontmatter ID,
    /// and also by its name when `by_name`, for a file no object matched.
    /// Without the journal the device can't tell a copy from a new file.
    /// Returns whether it did.
    pub(super) fn hold_lookalike(
        &mut self,
        found: &Found,
        live: &[(Id, Option<Id>, Carried)],
        by_name: bool,
    ) -> bool {
        let path = &found.file.relative_path;
        let domain = domain_of(path, &self.state.roots);
        let same = |content: &Carried| {
            content.revision == found.revision
                || (!found.object_id.is_empty() && content.object_id == found.object_id)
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
        if alike {
            self.hold_unmapped(found, domain);
        }
        alike
    }

    /// Resolves a left copy: to the trash, or uploaded as a file of its own
    /// that everyone who reads its folder can read.
    pub(super) fn resolve_copy(&mut self, rid: Id, choice: HeldChoice) -> Result<(), SyncError> {
        let path = self.state.held[&rid].path.clone();
        match choice {
            HeldChoice::KeepBoth => {
                return Err(SyncError::Invalid("a copy has no version to keep".into()));
            }
            HeldChoice::KeepLive => {
                if let Some(revision) = self.engine.hash_synced(&path).map_err(core)? {
                    self.engine.delete_synced(&path, &revision).map_err(core)?;
                }
                self.forget_copy(&rid);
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
                self.forget_copy(&rid);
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
                self.in_domain(domain, |sync| sync.sign_file(new, &found, Vec::new()))?;
            }
        }
        self.save()
    }
}

/// The last part of `path`, folded.
fn file_name(path: &str) -> String {
    fold(path.rsplit('/').next().unwrap_or(path))
}

/// Whether `revision` is one that a state of `object` named, so sync
/// already carried those bytes.
fn holds_revision(object: &Object, revision: &Digest) -> bool {
    object
        .states
        .values()
        .filter_map(|state| state.content.as_ref())
        .any(|content| content.revision == *revision)
}

//! The one rule for a file that is missing (docs/workspace-format/
//! sync-v2.md §9): a look that couldn't read everything settles nothing
//! about a restricted file that isn't where it was. A file that doesn't read
//! may be that one, on its way to people who couldn't read it before. Until
//! it reads, sync signs no delete, lets go of no question and keeps the file
//! ID it knew. Counting a file as gone takes a [`Gone`], and only this module
//! makes one, so code that skips the rule doesn't compile.
//!
//! What was unread before the file went missing can't be that file. The
//! journal remembers it, so a file that never reads holds nothing up for
//! long.

use std::collections::{BTreeMap, BTreeSet};

use local_core::{SyncedFile, SyncedListing};
use sync_protocol::matching::domain_of;
use sync_protocol::types::Id;

use super::WorkspaceSync;
use super::capture::{SkipWhy, Skipped};
use super::copies::file_name;
use super::moves::MoveReview;
use super::state::Local;

/// Leave to count a file as gone.
pub(super) struct Gone(());

impl Gone {
    /// You said what becomes of the file.
    pub(super) fn by_your_answer() -> Self {
        Self(())
    }

    /// Sync itself put the file in the trash or gave its place away, or
    /// signs a delete again that it signed before.
    pub(super) fn by_sync() -> Self {
        Self(())
    }
}

/// What sync knew before a look: the files it listed, and where each
/// restricted file and each one that waits for you was.
#[derive(Default)]
pub(super) struct Before {
    files: Vec<SyncedFile>,
    objects: BTreeMap<Id, Local>,
    crossing: BTreeMap<Id, Local>,
    renumbered: bool,
}

/// What a look can't settle.
#[derive(Default)]
pub(super) struct Look {
    /// The files that something unread may be.
    hidden: BTreeSet<Id>,
    /// Those of them that something unread is, by its file ID, and where it
    /// is.
    unread: BTreeMap<Id, String>,
}

impl Look {
    /// Leave to count `rid`'s file as gone, unless something unread may be
    /// it.
    pub(super) fn gone(&self, rid: &Id) -> Option<Gone> {
        (!self.hidden.contains(rid)).then_some(Gone(()))
    }

    /// Whether what sits at `path` says nothing about `rid`, whose own place
    /// is `own`: its file may be one that doesn't read.
    pub(super) fn hides(&self, rid: &Id, own: Option<&str>, path: &str) -> bool {
        self.unread.contains_key(rid) || (self.hidden.contains(rid) && own == Some(path))
    }
}

/// A file or folder that didn't read.
struct Spot {
    path: String,
    /// A file's details, or `None` for a folder or a file without any.
    file: Option<SyncedFile>,
    why: SkipWhy,
}

impl Spot {
    /// How the journal remembers it: by its file ID, and by its size and
    /// time.
    fn marks(&self) -> Vec<u64> {
        let mark = |kind: &str, a: u64, b: i64| {
            let text = format!("{kind}\0{}\0{a}\0{b}", self.path);
            let digest = sync_protocol::crypto::hash(text.as_bytes());
            u64::from_le_bytes(digest.0[..8].try_into().expect("a digest is longer"))
        };
        match &self.file {
            None => vec![mark("place", 0, 0)],
            Some(file) => {
                let id = file.file_id.map(|id| mark("id", id, 0));
                let mut marks = vec![mark("times", file.size, file.modified_ns)];
                marks.extend(id);
                marks
            }
        }
    }

    /// Whether it is a folder with `path` in it, or `path` itself.
    fn holds(&self, path: &str) -> bool {
        self.path.is_empty()
            || path
                .strip_prefix(self.path.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }

    /// The domain its bytes, or those beneath it, would be read in.
    fn domain(&self, roots: &[sync_protocol::matching::RecordedRoot]) -> Option<Id> {
        match &self.file {
            Some(_) => domain_of(&self.path, roots),
            None => domain_of(&format!("{}/x", self.path), roots),
        }
    }
}

impl WorkspaceSync {
    /// Whether file IDs say nothing at this look: a drive that was
    /// unmounted, or a folder that came back from a copy, can give every
    /// file another one.
    pub(super) fn renumbered(&self, files: &[SyncedFile]) -> bool {
        let at: BTreeMap<&str, &SyncedFile> = files
            .iter()
            .map(|f| (f.relative_path.as_str(), f))
            .collect();
        let ids: BTreeSet<u64> = files.iter().filter_map(|f| f.file_id).collect();
        let mut replaced = false;
        let mut stays = false;
        for local in self.state.objects.values().filter_map(|o| o.local.as_ref()) {
            let Some(id) = local.file_id else {
                continue;
            };
            stays |= ids.contains(&id);
            let Some(file) = at.get(local.path.as_str()) else {
                continue;
            };
            if file.file_id.is_some_and(|now| now != id) {
                if (file.size, file.modified_ns) == (local.size, local.modified_ns) {
                    return true;
                }
                replaced = true;
            }
        }
        replaced && !stays
    }

    /// What sync knows before it follows the files of `listing`.
    pub(super) fn before(&self, listing: &SyncedListing) -> Before {
        if !self.needs_file_ids() {
            return Before::default();
        }
        // The listing leaves the markers out.
        let markers = self.marker_objects();
        let mut rids = self.state.objects.restricted();
        rids.extend(self.state.crossing.keys());
        rids.extend(self.state.held.iter().filter(|h| h.1.copy).map(|h| h.0));
        let local = |rid: Id| Some((rid, self.state.objects.get(&rid)?.local.clone()?));
        Before {
            files: listing.files.clone(),
            objects: rids
                .into_iter()
                .filter(|rid| !markers.contains(rid))
                .filter_map(local)
                .collect(),
            crossing: self.state.crossing.clone(),
            renumbered: self.renumbered(&listing.files),
        }
    }

    /// What the look that found `skipped` can't settle, given what sync knew
    /// `before` it. Each file it can't settle keeps the file ID it had.
    pub(super) fn settle_look(
        &mut self,
        before: Before,
        listing: &SyncedListing,
        skipped: &[Skipped],
    ) -> Look {
        let mut look = Look::default();
        if before.objects.is_empty() && before.crossing.is_empty() {
            self.state.seen_unread.clear();
            self.state.missing.clear();
            return look;
        }
        let spots = self.spots(&before, listing, skipped);
        let unread: BTreeSet<&str> = spots.iter().map(|spot| spot.path.as_str()).collect();
        let read: BTreeMap<&str, &SyncedFile> = before
            .files
            .iter()
            .map(|file| (file.relative_path.as_str(), file))
            .filter(|(path, _)| !unread.contains(path))
            .collect();
        let read_ids: BTreeSet<u64> = read.values().filter_map(|file| file.file_id).collect();
        let marked: Vec<(&Spot, Option<Id>, Vec<u64>)> = spots
            .iter()
            .map(|spot| (spot, spot.domain(&self.state.roots), spot.marks()))
            .collect();
        // What was there unread when each file went missing.
        let mut missing: BTreeMap<Id, BTreeSet<u64>> = BTreeMap::new();
        for (rid, inside) in &before.objects {
            let known = before.crossing.get(rid).unwrap_or(inside);
            let id = known.file_id.filter(|_| !before.renumbered);
            let there = read.get(known.path.as_str());
            let same_id = |file: &SyncedFile| id.is_some() && file.file_id == id;
            let stays = there.is_some_and(|file| {
                same_id(file)
                    || ((file.size, file.modified_ns) == (known.size, known.modified_ns)
                        && (id.is_none() || file.file_id.is_none()))
            });
            if stays || id.is_some_and(|id| read_ids.contains(&id)) {
                continue;
            }
            let object = self.state.objects.get(rid);
            let from = object.and_then(|object| object.domain);
            let copy = self.state.held.get(rid).is_some_and(|held| held.copy);
            let since = self.state.missing.get(rid);
            for (spot, to, marks) in &marked {
                if !copy && !self.reaches_more(from, *to) {
                    // Its own place is what doesn't open.
                    if there.is_none() && spot.holds(&known.path) {
                        look.hidden.insert(*rid);
                    }
                    continue;
                }
                let file = spot.file.as_ref();
                if file.is_some_and(same_id) {
                    look.unread.insert(*rid, spot.path.clone());
                    look.hidden.insert(*rid);
                    missing.entry(*rid).or_default().extend(marks);
                    break;
                }
                let own = there.is_none() && spot.holds(&known.path);
                let other_id = id.is_some() && file.is_some_and(|file| file.file_id.is_some());
                let same_name = file_name(&spot.path) == file_name(&known.path);
                let may_be = match spot.why {
                    // A cloud folder takes many files off the computer.
                    SkipWhy::NotDownloaded => same_name,
                    // Another app's copy of it has another ID.
                    SkipWhy::Unreadable | SkipWhy::IdentityConflict if there.is_none() => true,
                    _ => same_name || !other_id,
                };
                let within = |set: &BTreeSet<u64>| marks.iter().any(|mark| set.contains(mark));
                let before = within(&self.state.seen_unread) && !since.is_some_and(within);
                if own || (may_be && !before && !self.is_others(spot, rid)) {
                    look.hidden.insert(*rid);
                    missing.entry(*rid).or_default().extend(marks);
                }
            }
        }
        for rid in &look.hidden {
            let object = self.state.objects.get_mut(rid);
            if let (Some(local), Some(known)) = (
                object.and_then(|object| object.local.as_mut()),
                before.objects.get(rid),
            ) && local.path == known.path
            {
                local.file_id = known.file_id;
            }
            if let Some(known) = before.crossing.get(rid) {
                self.state.crossing.insert(*rid, known.clone());
            }
        }
        self.state.seen_unread = marked.into_iter().flat_map(|(_, _, m)| m).collect();
        self.state.missing = missing;
        look
    }

    /// Keeps the question about each file that waits outside its folder on
    /// screen while something unread is that file, or may be.
    pub(super) fn ask_while_unread(&mut self, look: &Look) {
        for rid in &look.hidden {
            let waits = self.state.crossing.get(rid).map(|local| local.path.clone());
            let Some(path) = look.unread.get(rid).cloned().or(waits) else {
                continue;
            };
            let from = self.object_domain(rid);
            let target = domain_of(&path, &self.state.roots);
            if !self.state.held.contains_key(rid) && self.reaches_more(from, target) {
                self.reviews.push(MoveReview {
                    rid: *rid,
                    path,
                    target,
                    people: self.audience_gain(from, target),
                });
            }
        }
    }

    /// Whether `spot` is the file of another object than `rid`, still at its
    /// place.
    fn is_others(&self, spot: &Spot, rid: &Id) -> bool {
        let Some(file) = &spot.file else {
            return false;
        };
        self.state.objects.iter().any(|(other, object)| {
            other != rid
                && object.local.as_ref().is_some_and(|local| {
                    local.path == spot.path
                        && local.file_id.is_some()
                        && local.file_id == file.file_id
                })
        })
    }

    /// Everything the look didn't read.
    fn spots(&self, before: &Before, listing: &SyncedListing, skipped: &[Skipped]) -> Vec<Spot> {
        let files: BTreeMap<&str, &SyncedFile> = before
            .files
            .iter()
            .chain(&listing.offline)
            .map(|file| (file.relative_path.as_str(), file))
            .collect();
        let mut spots: Vec<Spot> = skipped
            .iter()
            .filter(|skipped| skipped.why != SkipWhy::Symlink)
            .map(|skipped| Spot {
                path: skipped.path.clone(),
                file: files.get(skipped.path.as_str()).map(|file| (*file).clone()),
                why: skipped.why,
            })
            .collect();
        if !listing.complete {
            spots.push(Spot {
                path: String::new(),
                file: None,
                why: SkipWhy::Unreadable,
            });
        }
        spots
    }
}

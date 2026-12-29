//! Finding local changes (docs/workspace-format/sync-v2.md §9, §15): one
//! walk of the files the workspace scanner reports, compared with the files
//! the journal maps to objects. A file sync can't carry is reported. Within
//! one walk, a deleted file and a created one count as a move: a managed
//! file by its frontmatter ID, an ordinary file by its content revision and,
//! where the platform reports one, its file ID. Two files that share one
//! frontmatter ID don't sync as that object until you resolve the
//! `identity_conflict`.

use std::collections::{BTreeMap, BTreeSet};

use local_core::{ParsedMarkdown, SkipReason, SyncedFile, SyncedListing};
use sync_protocol::matching::fold;
use sync_protocol::records::{MAX_PAYLOAD_LEN, SyncPath};
use sync_protocol::types::{Digest, Id};

use super::state::{Local, Object};

/// Why sync leaves a file out, as Settings lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SkipWhy {
    /// A symbolic link.
    Symlink,
    /// A name with no UTF-8 form, in this folder.
    UnsupportedName,
    /// A path that breaks the canonical path rules of §13, such as a
    /// reserved root or an empty component.
    PathRules,
    /// The file can't be read.
    Unreadable,
    /// The file lives only in the cloud for now.
    NotDownloaded,
    /// Another file shares its frontmatter ID (`identity_conflict`).
    IdentityConflict,
    /// The file is above the 2 GiB limit of a blob (§21).
    TooLarge,
    /// The file is above the largest file the workspace owner's plan
    /// allows (§20).
    AbovePlan,
    /// The file sits beneath a local `.noura-domain` file found without a
    /// journal, and waits until you confirm where it goes (§9).
    HeldRoot,
    /// The file crossed into or out of a restricted folder, which is a
    /// move between domains (§9).
    CrossesRoot,
    /// This device can't write there, so the change stays in the file
    /// until it can (§14).
    CantWrite,
    /// It may quote a restricted folder, and more people would read it here
    /// than read that folder (§9).
    StaysHere,
    /// A page or a bootstrap hasn't finished, and it may have written this
    /// file itself (§15).
    WaitsForPage,
}

/// A file sync leaves out.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Skipped {
    /// Its path, or the folder that holds it; empty at the top.
    pub path: String,
    /// Why.
    pub why: SkipWhy,
}

/// A file the walk found, with what sync knows of its bytes.
#[derive(Clone, Debug)]
pub(crate) struct Found {
    pub file: SyncedFile,
    pub revision: Digest,
    pub object_id: String,
    /// The ID in its text, also of a file attached to a chat, which has no
    /// identity of its own: it says where the text came from.
    pub text_id: String,
    /// The bytes, when the walk read them.
    pub bytes: Option<Vec<u8>>,
}

impl Found {
    pub(crate) fn local(&self) -> Local {
        Local {
            path: self.file.relative_path.clone(),
            revision: self.revision,
            size: self.file.size,
            modified_ns: self.file.modified_ns,
            file_id: self.file.file_id,
        }
    }
}

/// One local change.
#[derive(Clone, Debug)]
pub(crate) enum Change {
    /// A new object.
    Create(Found),
    /// New bytes, a new path, or both, of a known object.
    Update { rid: Id, found: Found },
    /// The object's file is gone.
    Delete { rid: Id },
    /// A new file that may be a restricted one that left: its name says so,
    /// and the restricted file was replaced since the last look. It waits
    /// for you. So does one that a restricted file without a file ID may
    /// have become, `rid`'s when it has one.
    Ask { rid: Option<Id>, found: Found },
    /// The file didn't change; the walk only saw new times or a new ID.
    Touch { rid: Id, found: Found },
}

/// The frontmatter ID of a Markdown file's bytes, or empty.
pub(crate) fn object_id_of(path: &str, bytes: &[u8]) -> String {
    // A copy of a note attached to a chat keeps the note's ID in its text,
    // but it's no object, so it doesn't share the note's identity.
    if workspace_format::chat_files::chat_of_file(path).is_some() {
        return String::new();
    }
    text_id_of(path, bytes)
}

/// The ID in the text of the Markdown file at `path`, or empty, also when
/// the file has no identity.
pub(crate) fn text_id_of(path: &str, bytes: &[u8]) -> String {
    if !path.ends_with(".md") {
        return String::new();
    }
    match local_core::parse_markdown(path, bytes) {
        ParsedMarkdown::Managed(object) => object.id,
        _ => String::new(),
    }
}

/// Whether two file IDs can be one file's. One that is missing, as on a
/// volume without lasting IDs, rules nothing out.
fn same_file_id(left: Option<u64>, right: Option<u64>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left == right,
        _ => true,
    }
}

/// What a walk found, against the journal's `objects`. `read` returns a
/// file's revision, and its bytes when it read them, which it does for
/// Markdown files and files that fit inline; `markers` names the domain
/// markers, which the scanner leaves out and [`super::domains`] looks after;
/// `held` names objects that take no change for now, such as one under
/// review; `crossing` says where a file sits that waits for your answer
/// about leaving its domain, `widens` whether more people could read an
/// object at a path than where it is, and `narrows` whether fewer could;
/// `stray` says whether a restricted file that left its place without a
/// file ID may be this one, where more people could read it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn changes(
    listing: &SyncedListing,
    objects: &BTreeMap<Id, Object>,
    markers: &BTreeSet<Id>,
    held: &BTreeSet<Id>,
    waiting: &BTreeMap<String, Digest>,
    held_root: impl Fn(&str) -> bool,
    crossing: &BTreeMap<Id, Local>,
    replaced: &BTreeSet<Id>,
    widens: impl Fn(&Id, &str) -> bool,
    narrows: impl Fn(&Id, &str) -> bool,
    stray: impl Fn(&SyncedFile) -> bool,
    mut read: impl FnMut(&SyncedFile) -> Option<(Digest, Option<Vec<u8>>)>,
) -> (Vec<Change>, Vec<Skipped>) {
    let mut skipped: Vec<Skipped> = listing
        .skipped
        .iter()
        .map(|s| Skipped {
            path: s.relative_path.clone().unwrap_or_default(),
            why: match s.reason {
                SkipReason::Symlink => SkipWhy::Symlink,
                SkipReason::UnsupportedName => SkipWhy::UnsupportedName,
                SkipReason::Unreadable => SkipWhy::Unreadable,
                SkipReason::NotDownloaded => SkipWhy::NotDownloaded,
            },
        })
        .collect();
    // Paths whose file may still exist, so their objects aren't deleted.
    let mut present: BTreeSet<String> = skipped.iter().map(|s| s.path.clone()).collect();
    // So may each one in a folder that doesn't open or isn't downloaded.
    let closed: Vec<String> = skipped
        .iter()
        .filter(|s| matches!(s.why, SkipWhy::Unreadable | SkipWhy::NotDownloaded))
        .filter(|s| !s.path.is_empty())
        .map(|s| format!("{}/", s.path))
        .collect();
    // Two objects can name one path: a file that waits outside its folder,
    // and a new one saved where it was. The file there tells which.
    let ids: BTreeMap<&str, Option<u64>> = listing
        .files
        .iter()
        .map(|file| (file.relative_path.as_str(), file.file_id))
        .collect();
    let mut by_path: BTreeMap<&str, Id> = BTreeMap::new();
    let mut displaced: BTreeSet<Id> = BTreeSet::new();
    for (rid, object) in objects.iter().filter(|(rid, _)| !markers.contains(rid)) {
        let Some(local) = &object.local else {
            continue;
        };
        let path = local.path.as_str();
        // It waits outside: what sits at its old place is another file.
        let outside = crossing.get(rid).is_some_and(|waits| {
            waits.path != local.path
                && (ids.contains_key(waits.path.as_str())
                    || (waits.file_id.is_some()
                        && ids
                            .iter()
                            .any(|(at, id)| *at != path && *id == waits.file_id)))
        });
        if outside {
            displaced.insert(*rid);
            continue;
        }
        let is_there = |rid: &Id| {
            let id = objects[rid].local.as_ref().and_then(|l| l.file_id);
            id.is_some() && ids.get(path) == Some(&id)
        };
        match by_path.get(path).copied() {
            Some(first) if is_there(&first) => {
                displaced.insert(*rid);
            }
            other => {
                displaced.extend(other);
                by_path.insert(path, *rid);
            }
        }
    }

    let mut found: Vec<(Option<Id>, Found)> = Vec::new();
    for file in &listing.files {
        let path = file.relative_path.as_str();
        if SyncPath::new(path).is_err() {
            skipped.push(Skipped {
                path: path.to_owned(),
                why: SkipWhy::PathRules,
            });
            present.insert(path.to_owned());
            continue;
        }
        if held_root(path) {
            skipped.push(Skipped {
                path: path.to_owned(),
                why: SkipWhy::HeldRoot,
            });
            present.insert(path.to_owned());
            continue;
        }
        let known = by_path.get(path).copied();
        if known.is_none() && waiting.contains_key(path) {
            let same = read(file).is_some_and(|(revision, _)| waiting.get(path) == Some(&revision));
            if same {
                present.insert(path.to_owned());
                continue;
            }
        }
        let unchanged = known
            .and_then(|rid| objects[&rid].local.as_ref().map(|l| (rid, l)))
            .filter(|(_, l)| {
                l.size == file.size
                    && l.modified_ns == file.modified_ns
                    && same_file_id(l.file_id, file.file_id)
                    // Two files saved one after the other can have one size
                    // and one time, so where only a file ID would tell a
                    // restricted one from this one, its bytes do.
                    && !((l.file_id.is_none() || file.file_id.is_none()) && stray(file))
            });
        if let Some((rid, local)) = unchanged {
            found.push((
                Some(rid),
                Found {
                    file: file.clone(),
                    revision: local.revision,
                    object_id: objects[&rid].object_id.clone(),
                    text_id: objects[&rid].object_id.clone(),
                    bytes: None,
                },
            ));
            continue;
        }
        let Some((revision, bytes)) = read(file) else {
            skipped.push(Skipped {
                path: path.to_owned(),
                why: SkipWhy::Unreadable,
            });
            present.insert(path.to_owned());
            continue;
        };
        found.push((
            known,
            Found {
                file: file.clone(),
                revision,
                object_id: bytes
                    .as_deref()
                    .map(|bytes| object_id_of(path, bytes))
                    .unwrap_or_default(),
                text_id: bytes
                    .as_deref()
                    .map(|bytes| text_id_of(path, bytes))
                    .unwrap_or_default(),
                bytes,
            },
        ));
    }

    // Two files that share one frontmatter ID wait for you (v1.md).
    let mut by_id: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, f) in &found {
        if !f.object_id.is_empty() {
            *by_id.entry(f.object_id.as_str()).or_default() += 1;
        }
    }
    let conflicted: BTreeSet<String> = by_id
        .iter()
        .filter(|(_, n)| **n > 1)
        .map(|(id, _)| (*id).to_owned())
        .collect();
    let mut kept = Vec::new();
    for (rid, f) in found {
        if conflicted.contains(&f.object_id) {
            present.insert(f.file.relative_path.clone());
            skipped.push(Skipped {
                path: f.file.relative_path.clone(),
                why: SkipWhy::IdentityConflict,
            });
        } else {
            kept.push((rid, f));
        }
    }

    let seen: BTreeSet<&str> = kept
        .iter()
        .map(|(_, f)| f.file.relative_path.as_str())
        .collect();
    let mut away: Vec<Id> = objects
        .iter()
        .filter(|(rid, o)| {
            o.local.as_ref().is_some_and(|l| {
                displaced.contains(rid)
                    || !seen.contains(l.path.as_str())
                        && !present.contains(&l.path)
                        && !closed
                            .iter()
                            .any(|folder| l.path.starts_with(folder.as_str()))
            }) && !held.contains(rid)
                && !markers.contains(rid)
        })
        .map(|(rid, _)| *rid)
        .collect();
    let mut gone = if listing.complete {
        away.clone()
    } else {
        Vec::new()
    };
    gone.retain(|rid| !displaced.contains(rid) || crossing.contains_key(rid));

    let name = |path: &str| fold(path.rsplit('/').next().unwrap_or(path));
    // Whether `f` is the file of `rid`, which left for a place more people
    // read. That asks you first, so one trace of where it came from is
    // enough: its ID, its file ID, its bytes or where it sat when it last
    // asked, and, once nothing else claims `f`, its name.
    let left = |rid: &Id, f: &Found, by_name: bool| {
        let object = &objects[rid];
        let path = f.file.relative_path.as_str();
        let waited = crossing.get(rid);
        let known = object.local.iter().chain(waited);
        let mut traces = known.map(|local| {
            if by_name {
                name(&local.path) == name(path)
            } else {
                (local.file_id.is_some() && local.file_id == f.file.file_id)
                    || (f.file.size > 0 && local.revision == f.revision)
            }
        });
        let traced = traces.any(|same| same)
            || (!by_name
                && ((!f.object_id.is_empty() && object.object_id == f.object_id)
                    || waited.is_some_and(|l| l.path == path)));
        traced && widens(rid, path)
    };
    let mut out = Vec::new();
    let mut created = Vec::new();
    let mut known = Vec::new();
    for (rid, f) in kept {
        match rid {
            Some(rid) if held.contains(&rid) => {}
            Some(rid) => known.push((rid, f)),
            None => created.push(f),
        }
    }
    // A file that left for a place more people read, where it took another
    // one's place, while an app saved a new one where it was.
    let there: BTreeSet<u64> = known.iter().filter_map(|(_, f)| f.file.file_id).collect();
    let mut index = 0;
    while index < known.len() {
        let (rid, f) = &known[index];
        let id = objects[rid].local.as_ref().and_then(|l| l.file_id);
        if f.file.file_id == id || id.is_none_or(|id| !there.contains(&id)) {
            index += 1;
            continue;
        }
        let taken = known.iter().position(|(other, g)| {
            other != rid && g.file.file_id == id && widens(rid, &g.file.relative_path)
        });
        let Some(taken) = taken else {
            index += 1;
            continue;
        };
        let rid = *rid;
        let found = known[taken].1.clone();
        created.push(known[index].1.clone());
        known.remove(index.max(taken));
        known.remove(index.min(taken));
        out.push(Change::Update { rid, found });
        index = 0;
    }
    for (rid, f) in known {
        let object = &objects[&rid];
        let local = object.local.as_ref().expect("mapped by path");
        let touched = local.size != f.file.size
            || local.modified_ns != f.file.modified_ns
            || (f.file.file_id.is_some() && local.file_id != f.file.file_id);
        if local.revision == f.revision {
            if touched {
                out.push(Change::Touch { rid, found: f });
            }
            continue;
        }
        // A file from a narrower domain took this one's place: it asks as
        // that file, and this one stays as it is until you answer.
        let same_id = !f.object_id.is_empty() && object.object_id == f.object_id;
        let same_file = same_id || (local.file_id.is_some() && local.file_id == f.file.file_id);
        let crossed = away
            .iter()
            .position(|other| left(other, &f, false))
            .or_else(|| {
                let mut others = away.iter();
                others.position(|other| {
                    !same_id
                        && left(other, &f, true)
                        && !created.iter().any(|g| left(other, g, false))
                })
            });
        if let Some(index) = crossed {
            let other = away.remove(index);
            gone.retain(|rid| *rid != other);
            out.push(Change::Update {
                rid: other,
                found: f,
            });
            continue;
        }
        // The file moved to another domain, and an app saved another one at
        // the place it left. A way out asks you, so its file ID is enough.
        // Without one, what it holds or its name tells of a way in.
        let moved = created.iter().position(|g: &Found| {
            let by_id = local.file_id.is_some() && g.file.file_id == local.file_id;
            !same_file
                && same_file_id(local.file_id, g.file.file_id)
                && ((by_id && widens(&rid, &g.file.relative_path))
                    || ((g.revision == local.revision
                        || name(&g.file.relative_path) == name(&local.path)
                        || (!g.object_id.is_empty() && g.object_id == object.object_id))
                        && narrows(&rid, &g.file.relative_path)))
        });
        if let Some(index) = moved {
            let found = created.remove(index);
            out.push(Change::Update { rid, found });
            created.push(f);
            continue;
        }
        // A file whose frontmatter ID changed to another object's is
        // that object now, and the old one went away.
        let replaced = !object.object_id.is_empty()
            && !f.object_id.is_empty()
            && object.object_id != f.object_id;
        if replaced {
            gone.push(rid);
            created.push(f);
        } else if !same_id && stray(&f.file) {
            out.push(Change::Ask {
                rid: Some(rid),
                found: f,
            });
        } else {
            out.push(Change::Update { rid, found: f });
        }
    }

    // Moves: a managed file by its ID, an ordinary file by its revision and
    // file ID.
    let mut unclaimed = Vec::new();
    for f in created {
        let matched = away
            .iter()
            .position(|rid| left(rid, &f, false))
            .map(|index| away[index])
            .or_else(|| {
                let mut gone = gone.iter();
                gone.find(|rid| {
                    let object = &objects[*rid];
                    let local = object.local.as_ref().expect("gone files had one");
                    if !f.object_id.is_empty() || !object.object_id.is_empty() {
                        object.object_id == f.object_id
                    } else {
                        local.revision == f.revision && same_file_id(local.file_id, f.file.file_id)
                    }
                })
                .copied()
            });
        match matched {
            Some(rid) => {
                gone.retain(|other| *other != rid);
                away.retain(|other| *other != rid);
                out.push(Change::Update { rid, found: f });
            }
            None => unclaimed.push(f),
        }
    }
    // The moves come first, so a new file is checked against them.
    let mut new = Vec::new();
    for f in unclaimed {
        match away.iter().position(|rid| left(rid, &f, true)) {
            Some(index) => {
                let rid = away.remove(index);
                gone.retain(|other| *other != rid);
                out.push(Change::Update { rid, found: f });
            }
            None => {
                let path = f.file.relative_path.as_str();
                let alike = replaced.iter().any(|rid| {
                    let waited = crossing.get(rid);
                    let mut places = objects[rid].local.iter().chain(waited);
                    places.any(|at| name(&at.path) == name(path)) && widens(rid, path)
                });
                new.push(if alike || stray(&f.file) {
                    Change::Ask {
                        rid: None,
                        found: f,
                    }
                } else {
                    Change::Create(f)
                });
            }
        }
    }
    out.append(&mut new);
    out.extend(gone.into_iter().map(|rid| Change::Delete { rid }));
    skipped.sort();
    skipped.dedup();
    (out, skipped)
}

/// Whether a file's payload would pass the inline limit: its bytes plus the
/// payload's other fields stay at or below 262,144 bytes (§13).
pub(crate) fn fits_inline(path: &str, object_id: &str, size: u64) -> bool {
    // tag, rid, kind, object_id, path, revision, form, length, origin.
    let overhead = 21 + 16 + 1 + 2 + object_id.len() + 4 + path.len() + 32 + 1 + 4 + 1;
    size as usize + overhead <= MAX_PAYLOAD_LEN
}

#[cfg(test)]
mod tests {
    use super::*;
    use local_core::SkippedEntry;

    fn file(path: &str, size: u64, id: u64) -> SyncedFile {
        SyncedFile {
            relative_path: path.into(),
            size,
            modified_ns: 1,
            file_id: Some(id),
        }
    }

    fn object(path: &str, bytes: &[u8], id: u64, object_id: &str) -> Object {
        Object {
            object_id: object_id.into(),
            local: Some(Local {
                path: path.into(),
                revision: sync_protocol::crypto::hash(bytes),
                size: bytes.len() as u64,
                modified_ns: 1,
                file_id: Some(id),
            }),
            ..Object::default()
        }
    }

    const NOTE: &[u8] = b"---\nid: note_01j9z3y7q8r2s4t6v8w0x2y4z6\ntype: note\n---\n# Plan\n";
    const EDITED: &[u8] = b"---\nid: note_01j9z3y7q8r2s4t6v8w0x2y4z6\ntype: note\n---\n# Plan 2\n";

    fn run(
        listing: SyncedListing,
        objects: &BTreeMap<Id, Object>,
        files: &[(&str, &[u8])],
    ) -> (Vec<Change>, Vec<Skipped>) {
        let files: BTreeMap<String, Vec<u8>> = files
            .iter()
            .map(|(p, b)| ((*p).to_owned(), b.to_vec()))
            .collect();
        changes(
            &listing,
            objects,
            &BTreeSet::new(),
            &BTreeSet::new(),
            &BTreeMap::new(),
            |_| false,
            &BTreeMap::new(),
            &BTreeSet::new(),
            |_, _| false,
            |_, _| false,
            |_| false,
            |f| {
                files
                    .get(&f.relative_path)
                    .map(|b| (sync_protocol::crypto::hash(b), Some(b.clone())))
            },
        )
    }

    #[test]
    fn an_ordinary_file_renamed_within_one_walk_is_a_move() {
        let rid = Id([1; 16]);
        let objects = BTreeMap::from([(rid, object("a.png", b"png", 5, ""))]);
        let listing = SyncedListing {
            files: vec![file("b.png", 3, 5)],
            skipped: vec![],
            complete: true,
            ..SyncedListing::default()
        };
        let (changes, _) = run(listing, &objects, &[("b.png", b"png")]);
        assert!(matches!(
            changes.as_slice(),
            [Change::Update { rid: r, found }] if *r == rid && found.file.relative_path == "b.png"
        ));
    }

    #[test]
    fn same_bytes_under_another_file_id_is_a_delete_and_a_create() {
        let rid = Id([1; 16]);
        let objects = BTreeMap::from([(rid, object("a.png", b"png", 5, ""))]);
        let listing = SyncedListing {
            files: vec![file("b.png", 3, 6)],
            skipped: vec![],
            complete: true,
            ..SyncedListing::default()
        };
        let (changes, _) = run(listing, &objects, &[("b.png", b"png")]);
        assert!(matches!(
            changes.as_slice(),
            [Change::Create(_), Change::Delete { .. }]
        ));
    }

    #[test]
    fn a_managed_file_moved_and_edited_keeps_its_object() {
        let rid = Id([1; 16]);
        let objects = BTreeMap::from([(
            rid,
            object("Old.md", NOTE, 5, "note_01j9z3y7q8r2s4t6v8w0x2y4z6"),
        )]);
        let listing = SyncedListing {
            files: vec![file("New/Plan.md", EDITED.len() as u64, 9)],
            skipped: vec![],
            complete: true,
            ..SyncedListing::default()
        };
        let (changes, _) = run(listing, &objects, &[("New/Plan.md", EDITED)]);
        assert!(matches!(
            changes.as_slice(),
            [Change::Update { rid: r, found }] if *r == rid && found.bytes.as_deref() == Some(EDITED)
        ));
    }

    #[test]
    fn two_files_with_one_frontmatter_id_wait() {
        let rid = Id([1; 16]);
        let objects = BTreeMap::from([(
            rid,
            object("Plan.md", NOTE, 5, "note_01j9z3y7q8r2s4t6v8w0x2y4z6"),
        )]);
        let listing = SyncedListing {
            files: vec![
                file("Copy.md", NOTE.len() as u64, 6),
                file("Plan.md", NOTE.len() as u64, 7),
            ],
            skipped: vec![],
            complete: true,
            ..SyncedListing::default()
        };
        let (changes, skipped) = run(listing, &objects, &[("Copy.md", NOTE), ("Plan.md", NOTE)]);
        assert!(changes.is_empty(), "{changes:?}");
        assert_eq!(skipped.len(), 2);
        assert!(skipped.iter().all(|s| s.why == SkipWhy::IdentityConflict));
    }

    #[test]
    fn posix_names_pass_the_path_rules_and_invalid_paths_are_reported() {
        let rid = Id([1; 16]);
        let objects = BTreeMap::from([(rid, object("Cloud.md", b"x", 5, ""))]);
        let listing = SyncedListing {
            files: vec![
                file("PDFs/HEC: Lecture?.pdf", 1, 1),
                file("Notes/CON", 1, 2),
                file("Plan.md ", 1, 3),
                file(".git/config", 1, 4),
                file("Notes//Plan.md", 1, 5),
            ],
            skipped: vec![SkippedEntry {
                relative_path: Some("Cloud.md".into()),
                reason: SkipReason::NotDownloaded,
            }],
            complete: true,
            ..SyncedListing::default()
        };
        let (changes, skipped) = run(
            listing,
            &objects,
            &[
                ("PDFs/HEC: Lecture?.pdf", b"x"),
                ("Notes/CON", b"x"),
                ("Plan.md ", b"x"),
            ],
        );
        assert_eq!(changes.len(), 3, "{changes:?}");
        assert!(
            changes
                .iter()
                .all(|change| matches!(change, Change::Create(_)))
        );
        let whys: Vec<(&str, SkipWhy)> = skipped.iter().map(|s| (s.path.as_str(), s.why)).collect();
        assert!(whys.contains(&(".git/config", SkipWhy::PathRules)));
        assert!(whys.contains(&("Notes//Plan.md", SkipWhy::PathRules)));
        assert!(whys.contains(&("Cloud.md", SkipWhy::NotDownloaded)));
        assert!(!whys.iter().any(|(path, _)| *path == "Notes/CON"));
    }

    #[test]
    fn an_incomplete_walk_deletes_nothing() {
        let rid = Id([1; 16]);
        let objects = BTreeMap::from([(rid, object("a.png", b"png", 5, ""))]);
        let listing = SyncedListing {
            files: vec![],
            skipped: vec![],
            complete: false,
            ..SyncedListing::default()
        };
        let (changes, _) = run(listing, &objects, &[]);
        assert!(changes.is_empty());
    }

    #[test]
    fn the_inline_limit_counts_the_payload_fields() {
        assert!(fits_inline("a.md", "", 200_000));
        assert!(!fits_inline("a.md", "", 262_144));
    }
}

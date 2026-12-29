//! Chats, runs and files that took in text of a restricted folder
//! (docs/workspace-format/sync-v2.md §9). Their mark lies beside them, in
//! `local_core::HERE_FILE`, and says it before the text reaches the file.
//! This device leaves a marked chat out as it leaves out a file it can't
//! write, so nothing of it depends on the journal. Any other marked file
//! waits for you as a copy of a moved one does.

use std::collections::{BTreeMap, BTreeSet};

use local_core::{
    Covered, Loose, RestrictedFile, RestrictedFiles, Source, SyncedListing, WHOLE_FOLDER,
    WaitingText, merge_sources,
};
use sync_protocol::matching::{RecordedRoot, domain_of};
use sync_protocol::types::{Digest, Id};

use super::super::SyncError;
use super::capture::Found;
use super::rebuild::HeldChoice;
use super::state::Local;
use super::{SkipWhy, Skipped, WorkspaceSync, core};

/// Whether a mark covers a chat, or what belongs to one, and not a file of
/// its own.
fn of_chat(covered: &Covered) -> bool {
    covered.name == WHOLE_FOLDER || covered.kept.chat.is_some()
}

impl WorkspaceSync {
    /// The line for the file at `path` when it stays here with its chat.
    pub(super) fn left_here(&self, path: &str) -> Option<Skipped> {
        let covered = self.engine.synced_held_here(path)?;
        of_chat(&covered).then(|| Skipped {
            path: path.to_owned(),
            why: SkipWhy::StaysHere,
        })
    }

    /// Whether a run's text keeps the file at `path` here by itself, so it
    /// waits for your answer.
    fn is_kept_file(&self, path: &str) -> bool {
        let covered = self.engine.synced_held_here(path);
        covered.is_some_and(|covered| !of_chat(&covered))
    }

    /// Settles the question about `rid`, whose file `found` moved with your
    /// yes. The move is signed, so what doesn't settle asks once more.
    pub(super) fn answered_move(&mut self, rid: &Id, found: &Found) {
        let Some(answers) = self.confirmed_moves.remove(rid) else {
            return;
        };
        let mut asked = WaitingText::default();
        for answer in &answers {
            merge_sources(&mut asked.read, &answer.text().read);
        }
        let (path, revision) = (&found.file.relative_path, found.revision.to_hex());
        if let Err(error) = self.engine.answered_here(path, &revision, &asked) {
            tracing::warn!(code = %error.code, "a moved file stays marked");
        }
    }

    /// Settles what waits in the file of `rid` at `path` as you answered: it
    /// syncs, or it goes to the trash, where it waits if it comes back.
    pub(super) fn answer_kept_file(
        &self,
        rid: &Id,
        path: &str,
        choice: HeldChoice,
    ) -> Result<(), SyncError> {
        match choice {
            HeldChoice::KeepMine => self.engine.forget_typed(path),
            HeldChoice::KeepLive => {
                let sources = self.waits_from(rid, path);
                self.engine.note_trashed(path, &sources)
            }
            HeldChoice::KeepBoth => Ok(()),
        }
        .map_err(core)?;
        let covered = self.engine.synced_held_here(path);
        let Some(covered) = covered.filter(|covered| !of_chat(covered)) else {
            return Ok(());
        };
        match choice {
            HeldChoice::KeepMine => self.engine.sync_anyway(&covered.folder, &covered.name),
            HeldChoice::KeepLive => self.engine.forget_here(&covered.folder, &covered.name),
            HeldChoice::KeepBoth => Ok(()),
        }
        .map_err(core)
    }

    /// The restricted folders whose text the file of `rid` at `path` may
    /// hold, which waits for your answer: every one when nothing names them.
    fn waits_from(&self, rid: &Id, path: &str) -> Vec<Source> {
        let to = domain_of(path, &self.state.roots);
        let now = self.moved_to(rid).filter(|_| self.is_left_copy(rid));
        let mut named: BTreeSet<Id> = now.into_iter().collect();
        let gains = self.gains(Some(rid), path, None, to);
        named.extend(gains.folders());
        let roots = self.state.roots.iter();
        let mut roots: Vec<&RecordedRoot> = roots.collect();
        if roots.iter().any(|root| named.contains(&root.domain)) {
            roots.retain(|root| named.contains(&root.domain));
        }
        roots
            .into_iter()
            .map(|root| Source {
                path: root.folder.clone(),
                domain: root.domain.to_hex(),
                waits: None,
            })
            .collect()
    }

    /// Keeps on the list what `rid`'s file held while it waited for your
    /// answer, as it went away: if it comes back, it waits again.
    pub(super) fn waited_until_gone(&self, rid: &Id) -> Result<(), SyncError> {
        let Some(object) = self.state.objects.get(rid) else {
            return Ok(());
        };
        let copy = self.state.held.get(rid).is_some_and(|held| held.copy);
        let own = object.local.as_ref().filter(|_| copy);
        let Some(local) = self.state.crossing.get(rid).or(own) else {
            return Ok(());
        };
        let sources = self.waits_from(rid, &local.path);
        let file = RestrictedFile {
            domain: String::new(),
            object_id: object.object_id.clone(),
            path: local.path.clone(),
            file_id: local.file_id,
            revision: local.revision.to_hex(),
            size: local.size,
            waits: true,
        };
        self.engine.note_gone(&file, &sources).map_err(core)
    }

    /// Keeps what waited in `rid`'s file on the list too when `found` is
    /// there now with other bytes: it may be another file, or a backup has
    /// the old ones.
    pub(super) fn waited_until_replaced(&self, rid: &Id, found: &Found) -> Result<(), SyncError> {
        let object = self.state.objects.get(rid);
        let known = self.state.crossing.get(rid);
        let known = known.or_else(|| object?.local.as_ref());
        let same = known.is_none_or(|known| known.revision == found.revision);
        let same_note =
            !found.object_id.is_empty() && object.is_some_and(|o| o.object_id == found.object_id);
        if same || same_note {
            return Ok(());
        }
        self.waited_until_gone(rid)
    }

    /// Whether the held file `rid` waits because of what a run read, which
    /// needs no notice outside Settings.
    pub fn held_for_a_run(&self, rid: &Id) -> bool {
        let held = self.state.held.get(rid);
        held.is_some_and(|held| {
            self.is_kept_file(&held.path) && !self.engine.synced_typed_here(&held.path)
        })
    }

    /// Whether a folder was restricted that this device hasn't looked for
    /// in its chats.
    pub(super) fn chats_unchecked(&self) -> bool {
        let checked = &self.state.chats_checked;
        self.state
            .roots
            .iter()
            .any(|root| !checked.contains(&root.domain))
    }

    /// Marks each chat that took in text of a folder before it was
    /// restricted, or in a Noura that wrote no marks. It reads the chats'
    /// own files, so neither the index nor an earlier journal matters.
    pub(super) fn check_chats(&mut self, listing: &SyncedListing) -> Result<(), SyncError> {
        self.publish_authors();
        let files: Vec<String> = listing
            .files
            .iter()
            .map(|file| file.relative_path.clone())
            .collect();
        self.engine.keep_chats_that_read(&files).map_err(core)?;
        let domains = self.state.roots.iter().map(|root| root.domain);
        self.state.chats_checked.extend(domains);
        Ok(())
    }

    /// Marks `found`, which changed while the commands `loose` worked in
    /// the workspace itself, unless Noura wrote it.
    pub(super) fn keep_loose(
        &self,
        loose: &[(String, Loose)],
        found: &Found,
    ) -> Result<(), SyncError> {
        if loose.is_empty() {
            return Ok(());
        }
        let path = self.engine.sync_local_path(&found.file.relative_path);
        if self.engine.wrote_itself(&path, &found.revision.to_hex()) {
            return Ok(());
        }
        self.keep_changed(loose, &path)
    }

    /// The same for the files this look newly leaves out, which it can't
    /// look at again once it forgets the commands.
    pub(super) fn keep_loose_skips(
        &self,
        loose: &[(String, Loose)],
        skipped: &[Skipped],
    ) -> Result<(), SyncError> {
        for line in skipped {
            let unread = matches!(
                line.why,
                SkipWhy::Unreadable | SkipWhy::IdentityConflict | SkipWhy::HeldRoot
            );
            if unread && !loose.is_empty() && !self.skipped.contains(line) {
                self.keep_changed(loose, &self.engine.sync_local_path(&line.path))?;
            }
        }
        Ok(())
    }

    fn keep_changed(&self, loose: &[(String, Loose)], path: &str) -> Result<(), SyncError> {
        for (_, loose) in loose {
            self.engine
                .keep_file_here(path, &loose.sources)
                .map_err(core)?;
        }
        Ok(())
    }

    /// The files that belong to a restricted folder, wherever they are now,
    /// for the engine: a file you moved out counts until you confirm it. What
    /// a waiting copy holds came from one of the folders.
    pub(super) fn restricted_files(&self) -> RestrictedFiles {
        let mut files = Vec::new();
        let mut add = |domain: &Id, object_id: &str, local: &Local, waits: bool| {
            files.push(RestrictedFile {
                domain: domain.to_hex(),
                object_id: object_id.to_owned(),
                path: local.path.clone(),
                file_id: local.file_id,
                revision: local.revision.to_hex(),
                size: local.size,
                waits,
            });
        };
        let markers = self.marker_objects();
        for (rid, object) in self.state.objects.iter() {
            let Some(local) = object.local.as_ref().filter(|_| !markers.contains(rid)) else {
                continue;
            };
            if let Some(domain) = &object.domain {
                add(domain, &object.object_id, local, false);
                if let Some(outside) = self.state.crossing.get(rid) {
                    add(domain, &object.object_id, outside, true);
                }
            }
            if self.state.held.get(rid).is_some_and(|held| held.copy) {
                for root in &self.state.roots {
                    add(&root.domain, &object.object_id, local, true);
                }
            }
        }
        let folder = |root: &RecordedRoot| (root.domain.to_hex(), root.folder.clone());
        let ids = self.state.file_ids.iter();
        RestrictedFiles {
            folders: self.state.roots.iter().map(folder).collect(),
            files,
            file_ids: ids.map(|(d, ids)| (d.to_hex(), ids.clone())).collect(),
        }
    }

    /// Lets a chat sync again once you confirmed the move of what it read,
    /// if it read nothing else that stays: whoever reads the chat has the
    /// very text by now.
    pub(super) fn settle_what_chats_read(&mut self) -> Result<(), SyncError> {
        let crossing = self.state.crossing.values().map(|local| &local.path);
        let held = self.state.held.values().map(|held| &held.path);
        let waiting: Vec<String> = crossing.chain(held).cloned().collect();
        let now = (waiting, self.lines_here());
        if now == self.answers_seen {
            return Ok(());
        }
        let mut freed = false;
        for line in &now.1 {
            let Some(covered) = self.engine.synced_held_here(line) else {
                continue;
            };
            let to = domain_of(line, &self.state.roots);
            let read = covered.kept.sources.iter();
            let synced: BTreeSet<String> = read
                .filter_map(|source| source.waits.clone())
                .filter(|read| {
                    Digest::from_hex(read).is_some_and(|read| self.synced_for(&read, to))
                })
                .collect();
            if !synced.is_empty() {
                self.engine
                    .settle_sources(&covered.folder, &covered.name, &synced)
                    .map_err(core)?;
                freed = true;
            }
        }
        self.answers_seen = now;
        if freed {
            self.finding.walk_again();
        }
        Ok(())
    }

    /// The chat that the file at `path` stays here with, by its folder, or
    /// the file itself when its chat is gone, with its mark.
    fn chat_of_left(&self, path: &str) -> Option<(String, Covered)> {
        let covered = self.engine.synced_held_here(path)?;
        let folder = match &covered.kept.chat {
            Some(chat) => self
                .engine
                .chat_folder(chat)
                .unwrap_or_else(|_| path.to_owned()),
            None => covered.folder.clone(),
        };
        Some((folder, covered))
    }

    /// The chats that stay on this computer, each by its folder with its
    /// title.
    pub fn chats_here(&self) -> Vec<(String, String)> {
        let mut chats = BTreeMap::new();
        for line in self.lines_here() {
            if let Some((folder, _)) = self.chat_of_left(&line) {
                chats
                    .entry(folder)
                    .or_insert_with_key(|folder| self.engine.chat_title_in(folder));
            }
        }
        chats
            .into_iter()
            .map(|(folder, title)| (folder.clone(), title.unwrap_or(folder)))
            .collect()
    }

    fn lines_here(&self) -> Vec<String> {
        let here = self.skipped.iter();
        here.filter(|line| line.why == SkipWhy::StaysHere)
            .map(|line| line.path.clone())
            .collect()
    }

    /// Lets the chat in `folder` sync with the records and questions of its
    /// runs, as you asked.
    pub fn sync_chat_anyway(&mut self, folder: &str) -> Result<(), SyncError> {
        for line in self.lines_here() {
            if let Some((of, covered)) = self.chat_of_left(&line)
                && of == folder
            {
                self.engine
                    .sync_anyway(&covered.folder, &covered.name)
                    .map_err(core)?;
            }
        }
        self.finding.walk_again();
        Ok(())
    }
}

//! Chats, runs and files that took in text of a restricted folder
//! (docs/workspace-format/sync-v2.md §9). Their mark lies beside them, in
//! `local_core::HERE_FILE`, and says it before the text reaches the file.
//! This device leaves a marked chat out as it leaves out a file it can't
//! write, so nothing of it depends on the journal. Any other marked file
//! waits for you as a copy of a moved one does.

use std::collections::BTreeMap;

use local_core::{Covered, Loose, SyncedListing, WHOLE_FOLDER};
use sync_protocol::types::Id;

use super::super::SyncError;
use super::capture::Found;
use super::rebuild::HeldChoice;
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

    /// Whether the file at `path` stays here by itself, so it waits for
    /// your answer.
    pub(super) fn is_kept_file(&self, path: &str) -> bool {
        let covered = self.engine.synced_held_here(path);
        covered.is_some_and(|covered| !of_chat(&covered))
    }

    /// Settles the mark of the file at `path` as you answered: it syncs, or
    /// its text went to the trash.
    pub(super) fn answer_kept_file(&self, path: &str, choice: HeldChoice) -> Result<(), SyncError> {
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

    /// Whether the held file `rid` waits because of what a run read, which
    /// needs no notice outside Settings.
    pub fn held_for_a_run(&self, rid: &Id) -> bool {
        let held = self.state.held.get(rid);
        held.is_some_and(|held| self.is_kept_file(&held.path))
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

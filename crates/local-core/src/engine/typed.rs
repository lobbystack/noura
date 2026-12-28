//! Text that waits for your answer before more people can read it
//! (docs/workspace-format/sync-v2.md §9): words you typed in a restricted
//! folder that a window saved where more people read, since someone moved
//! the note before the save, and what an AI run that read such a folder
//! wrote there.
//!
//! This list covers the time until sync looks at the file and holds it in
//! its journal, and a lost journal. It knows the file by its path, its file
//! ID, its note's stable ID or its exact bytes, so the text waits under any
//! name and in any copy. An entry goes to disk before the text, and your
//! answer takes it away. A run's text has a mark beside its file too, which
//! `here` keeps: the list brings that mark along.
//!
//! The entry of a file that went away stays, since the file can come back
//! from the trash or from outside the workspace. Then its old path says
//! nothing, as another file may be there. It ends with your yes to such a
//! file, once everyone could read its bytes anyway, or after
//! [`GONE_KEPT_FOR`] without a file like it.

use std::sync::PoisonError;

use super::here::parent;
use super::*;

const OPERATION: &str = "typed_words";

/// The list, which never syncs.
const TYPED_FILE: &str = ".noura/typed-words.json";

/// The largest note read to tell which one it is.
const MAX_NOTE: u64 = 16 << 20;

/// How many seconds the entry of a file that went away stays: 90 days.
const GONE_KEPT_FOR: u64 = 90 * 24 * 60 * 60;

/// The most entries of files that went away from one place. Another app that
/// saves there leaves one behind each time.
const MOST_GONE: usize = 20;

/// A file that holds such text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct TypedWords {
    path: String,
    #[serde(default)]
    file_id: Option<u64>,
    /// The note's stable ID, or empty.
    #[serde(default)]
    object_id: String,
    /// The file's revision, or empty.
    #[serde(default)]
    revision: String,
    #[serde(default)]
    size: u64,
    /// The restricted folders you typed it in.
    #[serde(default)]
    sources: Vec<Source>,
    /// The restricted folders a run read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    read: Vec<Source>,
    /// When the file went away, or when one like it was last here, in Unix
    /// seconds. `None` while it's at `path`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gone: Option<u64>,
}

impl TypedWords {
    fn is_at(&self, path: &str) -> bool {
        self.gone.is_none() && self.path == path
    }
}

/// The text in a file that came from restricted folders.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitingText {
    /// The folders you typed it in.
    pub typed: Vec<Source>,
    /// The folders a run read.
    pub read: Vec<Source>,
    /// Whether the list of typed words didn't read, so the file may hold
    /// some of any folder.
    pub unread: bool,
}

impl WaitingText {
    /// Whether this says everything that `other` does.
    pub fn covers(&self, other: &Self) -> bool {
        let all = |of: &[Source], within: &[Source]| of.iter().all(|s| within.contains(s));
        all(&other.typed, &self.typed)
            && all(&other.read, &self.read)
            && (self.unread || !other.unread)
    }

    /// Keeps the sources that `keep` says yes to.
    pub fn retain(&mut self, keep: impl Fn(&Source) -> bool) {
        self.typed.retain(&keep);
        self.read.retain(&keep);
    }

    pub(super) fn is_empty(&self) -> bool {
        self.typed.is_empty() && self.read.is_empty()
    }
}

impl WorkspaceEngine {
    /// Notes that `bytes`, about to be written at `path`, hold words you
    /// typed in the folders `typed_in`. Folders that everyone who reads the
    /// file reads don't count. A file that waits already goes on waiting
    /// with its new bytes. The entry is on disk when this returns, so the
    /// text can follow. Returns whether there is one: then
    /// [`Self::wrote_typed`] comes after the write.
    pub(super) fn note_typed(&self, path: &str, bytes: &[u8], typed_in: &[Source]) -> Result<bool> {
        let fewer = typed_in.iter().filter(|s| self.reaches_more(s, path));
        let text = WaitingText {
            typed: fewer.cloned().collect(),
            ..WaitingText::default()
        };
        self.note_waiting(path, Some(bytes), &text)
    }

    /// The same for the text of a run that read `sources`, whose mark is
    /// beside the file already. Without `bytes` the file is there.
    pub(super) fn note_read(
        &self,
        path: &str,
        bytes: Option<&[u8]>,
        sources: &[Source],
    ) -> Result<()> {
        let text = WaitingText {
            read: sources.to_vec(),
            ..WaitingText::default()
        };
        self.note_waiting(path, bytes, &text).map(|_| ())
    }

    /// The same for text that sync brings to `path`, as sync names it, from
    /// the folders `sources`, before it writes it.
    pub fn note_brought(&self, path: &str, bytes: &[u8], sources: &[Source]) -> Result<()> {
        let text = WaitingText {
            typed: sources.to_vec(),
            ..WaitingText::default()
        };
        let path = self.sync_local_path(path);
        self.note_waiting(&path, Some(bytes), &text).map(|_| ())
    }

    fn note_waiting(&self, path: &str, bytes: Option<&[u8]>, text: &WaitingText) -> Result<bool> {
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let mut list = match self.typed_list(&mut known) {
            Ok(list) => list.to_vec(),
            // Any other text can go in without the list: while it doesn't
            // read, everything waits.
            Err(_) if text.typed.is_empty() => return Ok(false),
            Err(error) => return Err(error),
        };
        let mut words = self.gathered(&list, path);
        self.seen_again(&mut list, path);
        merge_sources(&mut words.sources, &text.typed);
        merge_sources(&mut words.read, &text.read);
        if words.sources.is_empty() && words.read.is_empty() {
            return Ok(false);
        }
        match bytes {
            Some(bytes) => {
                words.object_id = note_id(path, bytes);
                words.revision = markdown::revision(bytes);
                words.size = bytes.len() as u64;
            }
            None => self.stamp(&mut words),
        }
        list.retain(|words| !words.is_at(path));
        list.push(words);
        self.keep_typed(&mut known, list)?;
        Ok(true)
    }

    /// Notes what the file at `path` is since this engine wrote it, when it
    /// waits.
    pub(super) fn wrote_typed(&self, path: &str) {
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let Ok(list) = self.typed_list(&mut known) else {
            return;
        };
        let mut list = list.to_vec();
        if let Some(words) = list.iter_mut().find(|words| words.is_at(path)) {
            self.stamp(words);
            if let Err(error) = self.keep_typed(&mut known, list) {
                tracing::warn!(code = %error.code, "a file's ID wasn't noted");
            }
        }
    }

    /// Notes that the file about to be written at `to` is a copy of the one
    /// at `from`: what waits in that one waits in the copy too, also when
    /// it waits because it left its folder. Returns whether anything does:
    /// then [`Self::wrote_typed`] comes after the write.
    pub(super) fn note_copy(&self, from: &str, to: &str) -> Result<bool> {
        self.note_again(to, &[], &self.waits_in(from))
    }

    /// All that waits in the file at `path`, also because it left its
    /// folder.
    pub(super) fn waits_in(&self, path: &str) -> WaitingText {
        let mut text = self.waiting_text(path);
        let mut left = self.still_with(path, &mut here::FolderFacts::default());
        for source in &mut left {
            source.waits = None;
        }
        merge_sources(&mut text.typed, &left);
        text
    }

    /// Notes that `bytes`, about to be written at `path`, hold `text`, which
    /// waited in another file or at another time.
    pub(super) fn note_again(&self, path: &str, bytes: &[u8], text: &WaitingText) -> Result<bool> {
        if text.is_empty() {
            return Ok(false);
        }
        self.mark_read(path, &text.read)?;
        self.note_waiting(path, Some(bytes), text)
    }

    /// Follows the file or the folder that this engine moved from `from` to
    /// `to`.
    pub(super) fn carry_typed(&self, from: &str, to: &str) {
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let Ok(list) = self.typed_list(&mut known) else {
            return;
        };
        let mut list = list.to_vec();
        let mut carried = false;
        for words in list.iter_mut().filter(|words| words.gone.is_none()) {
            let rest = words.path.strip_prefix(from);
            if let Some(rest) = rest.filter(|rest| rest.is_empty() || rest.starts_with('/')) {
                words.path = format!("{to}{rest}");
                carried = true;
            }
        }
        // Its file ID, its stable ID and its bytes still tell when this
        // fails.
        if carried && let Err(error) = self.keep_typed(&mut known, list) {
            tracing::warn!(code = %error.code, "a moved file wasn't noted");
        }
    }

    /// Whether the list has any file. While the list can't be read, sync
    /// can't tell what waits, so it stops at this error.
    pub fn has_typed(&self) -> Result<bool> {
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let list = self.typed_list(&mut known)?;
        let mut late = self
            .typed_late
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if !late.is_empty() {
            let mut list = list.to_vec();
            for words in late.iter() {
                went(&mut list, words.clone(), unix_seconds());
            }
            self.keep_typed(&mut known, list)?;
            late.clear();
        }
        Ok(known.as_ref().is_some_and(|list| !list.is_empty()))
    }

    /// Keeps `words`, whose file goes away while the list doesn't read.
    fn went_late(&self, words: TypedWords) {
        let late = self.typed_late.lock();
        late.unwrap_or_else(PoisonError::into_inner).push(words);
    }

    /// Whether the file at `path`, as sync names it, holds words you typed
    /// for fewer people that you haven't answered for.
    pub fn synced_typed_here(&self, path: &str) -> bool {
        let path = self.sync_local_path(path);
        let text = self.waiting_text(&path);
        text.typed.iter().any(|s| self.reaches_more(s, &path))
    }

    /// The text in the file at `path`, as sync names it, that came from
    /// restricted folders and that you haven't answered for, whoever reads
    /// the file now.
    pub fn synced_waiting(&self, path: &str) -> WaitingText {
        self.waiting_text(&self.sync_local_path(path))
    }

    pub(super) fn waiting_text(&self, path: &str) -> WaitingText {
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let mut text = match self.typed_list(&mut known) {
            Ok(list) => {
                let words = self.gathered(list, path);
                WaitingText {
                    typed: words.sources,
                    read: words.read,
                    unread: false,
                }
            }
            Err(error) => {
                tracing::warn!(code = %error.code, "the list of typed words didn't open");
                WaitingText {
                    unread: true,
                    ..WaitingText::default()
                }
            }
        };
        drop(known);
        if let Some(covered) = self.mark_over(path) {
            merge_sources(&mut text.read, &covered.kept.unshared());
        }
        text
    }

    /// Gives the file at `path`, as sync names it, an entry and a mark of
    /// its own when it's another file of the list under a new name, or a
    /// copy of one. Sync asks before it looks at what waits.
    pub fn follow_waiting(&self, path: &str) -> Result<()> {
        self.follow_typed(&self.sync_local_path(path))
    }

    fn follow_typed(&self, path: &str) -> Result<()> {
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let Ok(list) = self.typed_list(&mut known) else {
            return Ok(());
        };
        if list.iter().any(|words| words.is_at(path)) {
            return Ok(());
        }
        let mut words = self.gathered(list, path);
        if words.sources.is_empty() && words.read.is_empty() {
            return Ok(());
        }
        self.stamp(&mut words);
        self.mark_read(path, &words.read)?;
        let mut list = list.to_vec();
        self.seen_again(&mut list, path);
        list.push(words);
        self.keep_typed(&mut known, list)
    }

    /// Takes the file at `path`, as sync names it, off the list with every
    /// one like it that went away: more people may read it, as you
    /// answered. A list that doesn't read says nothing about the file, so
    /// there is nothing to take off.
    pub fn forget_typed(&self, path: &str) -> Result<()> {
        self.settle_waiting(path, None)
    }

    /// The same, but text of a run that isn't in `asked` stays.
    pub(super) fn settle_waiting(&self, path: &str, asked: Option<&WaitingText>) -> Result<()> {
        let path = self.sync_local_path(path);
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let Ok(list) = self.typed_list(&mut known) else {
            return Ok(());
        };
        let same = self.same_file(list, &path);
        if same.is_empty() {
            return Ok(());
        }
        let mut own = self.gathered(list, &path);
        let mut kept = Vec::new();
        for (at, words) in list.iter().enumerate() {
            if !same.contains(&at) {
                kept.push(words.clone());
            } else if words.gone.is_none() && words.path != path && self.is_file_at(&words.path) {
                // Another file, which goes on waiting as what it is now.
                let mut words = words.clone();
                self.stamp(&mut words);
                kept.push(words);
            }
        }
        own.sources.clear();
        own.read
            .retain(|s| asked.is_some_and(|asked| !asked.read.contains(s)));
        if !own.read.is_empty() {
            self.stamp(&mut own);
            kept.push(own);
        }
        self.keep_typed(&mut known, kept)
    }

    /// Notes which files of the list went away and what the others hold now,
    /// after sync looked at `files`, all that the workspace has, and holds
    /// in its journal what waits. The entries of files that are gone end
    /// once everyone can read their bytes, as `synced` says of a revision,
    /// or once they are too old. No write of this client comes in between.
    pub fn settle_typed(&self, files: &[SyncedFile], synced: impl Fn(&str) -> bool) -> Result<()> {
        let _guard = self.write_lock(OPERATION)?;
        let (mut gone, mut changed) = (Vec::new(), Vec::new());
        {
            let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
            let list = self.typed_list(&mut known)?.iter();
            for words in list.filter(|words| words.gone.is_none()) {
                if self.is_file_at(&words.path) {
                    let mut now = words.clone();
                    self.stamp(&mut now);
                    if now != *words {
                        changed.push((words.clone(), now));
                    }
                } else {
                    gone.push(words.clone());
                }
            }
        }
        // Another file may be there now and the one that waited elsewhere,
        // or a backup has what it held before an edit.
        let replaced = |words: &TypedWords, now: &TypedWords| {
            let same_note = !words.object_id.is_empty() && words.object_id == now.object_id;
            words.revision != now.revision && !same_note
        };
        let away = changed.iter().filter(|(words, now)| replaced(words, now));
        let away = away.map(|(words, _)| words).chain(&gone);
        let away = away.filter(|words| !synced(&words.revision));
        let away: Vec<TypedWords> = away.cloned().collect();
        if !away.is_empty() {
            for file in files {
                let path = self.sync_local_path(&file.relative_path);
                if !self.same_file(&away, &path).is_empty() {
                    self.follow_typed(&path)?;
                }
            }
        }
        let now = unix_seconds();
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let list = self.typed_list(&mut known)?;
        let mut kept = Vec::new();
        for words in list {
            if gone.contains(words) {
                // The very file has its entry where it is now.
                let moved = words.file_id.is_some()
                    && list
                        .iter()
                        .any(|other| other.file_id == words.file_id && !gone.contains(other));
                if !moved {
                    went(&mut kept, words.clone(), now);
                }
                continue;
            }
            if let Some((_, is)) = changed.iter().find(|(was, _)| was == words) {
                if replaced(words, is) {
                    went(&mut kept, words.clone(), now);
                }
                kept.push(is.clone());
                continue;
            }
            let ends = words.gone.is_some_and(|at| {
                now.saturating_sub(at) > GONE_KEPT_FOR || synced(&words.revision)
            });
            if !ends {
                kept.push(words.clone());
            }
        }
        self.keep_typed(&mut known, kept)
    }

    /// Notes that `file`, which waited for your answer with text of
    /// `sources`, went away, as sync knew it.
    pub fn note_gone(&self, file: &RestrictedFile, sources: &[Source]) -> Result<()> {
        let path = self.sync_local_path(&file.path);
        let read = self.waiting_text(&path).read;
        let words = TypedWords {
            path,
            file_id: file.file_id,
            object_id: file.object_id.clone(),
            revision: file.revision.clone(),
            size: file.size,
            sources: sources.to_vec(),
            read,
            gone: None,
        };
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let Ok(list) = self.typed_list(&mut known) else {
            self.went_late(words);
            return Ok(());
        };
        let mut list = list.to_vec();
        went(&mut list, words, unix_seconds());
        self.keep_typed(&mut known, list)
    }

    /// Notes that the file at `path`, as sync names it, is about to go to
    /// the trash as you answered. It holds text of `sources` and what waits
    /// in it, and waits again if it comes back.
    pub fn note_trashed(&self, path: &str, sources: &[Source]) -> Result<()> {
        let path = self.sync_local_path(path);
        let text = self.waiting_text(&path);
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let mut list = self.typed_list(&mut known).map(<[TypedWords]>::to_vec);
        let mut known_as = list.as_deref().unwrap_or_default().iter();
        let own = known_as.find(|words| words.is_at(&path)).cloned();
        if let Ok(list) = &mut list {
            list.retain(|words| !words.is_at(&path));
        }
        let mut words = own.unwrap_or_else(|| TypedWords {
            path,
            ..TypedWords::default()
        });
        self.stamp(&mut words);
        merge_sources(&mut words.sources, &text.typed);
        merge_sources(&mut words.sources, sources);
        merge_sources(&mut words.read, &text.read);
        let Ok(mut list) = list else {
            self.went_late(words);
            return Ok(());
        };
        went(&mut list, words, unix_seconds());
        self.keep_typed(&mut known, list)
    }

    /// Notes that sync wrote `bytes`, which everyone who reads the file has.
    /// A note's ID then no longer tells it from one that went away: only
    /// that one's bytes and its file ID do.
    pub(super) fn came_from_sync(&self, path: &str, bytes: &[u8]) {
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let Ok(list) = self.typed_list(&mut known) else {
            return;
        };
        if !list
            .iter()
            .any(|w| w.gone.is_some() && !w.object_id.is_empty())
        {
            return;
        }
        let id = note_id(path, bytes);
        let mut list = list.to_vec();
        for words in &mut list {
            if words.gone.is_some() && words.object_id == id {
                words.object_id.clear();
            }
        }
        if let Err(error) = self.keep_typed(&mut known, list) {
            tracing::warn!(code = %error.code, "a synced note may ask once more");
        }
    }

    /// Counts the days anew of each entry in `list` whose file went away
    /// and is, or is like, the one at `path`.
    fn seen_again(&self, list: &mut [TypedWords], path: &str) {
        for at in self.same_file(list, path) {
            if list[at].gone.is_some() {
                list[at].gone = Some(unix_seconds());
            }
        }
    }

    /// Puts a list that doesn't read beside a new one, once no file waits
    /// because of it any more. The files at `unsure`, as sync names them,
    /// may hold words that it said: those that wait for another reason, and
    /// those sync couldn't look at.
    pub fn replace_unread_list(&self, unsure: &[String]) -> Result<()> {
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        if self.typed_list(&mut known).is_ok() {
            return Ok(());
        }
        let sources = self.known_restricted();
        let waits = |path: &String| {
            let mut words = TypedWords {
                path: self.sync_local_path(path),
                sources: sources.clone(),
                ..TypedWords::default()
            };
            self.stamp(&mut words);
            words
        };
        let mut list: Vec<TypedWords> = unsure.iter().map(waits).collect();
        list.retain(|words| !words.sources.is_empty());
        let damaged = self.root.join(TYPED_FILE);
        let aside = (1..)
            .map(|n| {
                self.root
                    .join(format!(".noura/typed-words-damaged-{n}.json"))
            })
            .find(|path| std::fs::symlink_metadata(path).is_err());
        let aside = aside.unwrap_or_else(|| damaged.with_extension("damaged"));
        std::fs::copy(&damaged, &aside)
            .map(|_| ())
            .or_else(|_| std::fs::rename(&damaged, &aside))
            .map_err(|error| CoreError::io(error, OPERATION, Some(TYPED_FILE)))?;
        self.keep_typed(&mut known, list)
    }

    /// What `list` says about the file at `path`, as an entry of its own.
    fn gathered(&self, list: &[TypedWords], path: &str) -> TypedWords {
        let mut words = TypedWords {
            path: path.to_owned(),
            ..TypedWords::default()
        };
        for at in self.same_file(list, path) {
            merge_sources(&mut words.sources, &list[at].sources);
            merge_sources(&mut words.read, &list[at].read);
        }
        words
    }

    /// The entries of the file at `path`: the one of that place, and each
    /// whose file this one is or was copied from. On a drive without file
    /// IDs its stable ID or its bytes tell. The place of a file that went
    /// away says nothing.
    fn same_file(&self, list: &[TypedWords], path: &str) -> Vec<usize> {
        if list.is_empty() {
            return Vec::new();
        }
        let on_disk = self.root.join(path);
        let metadata = std::fs::symlink_metadata(&on_disk).ok();
        let metadata = metadata.filter(std::fs::Metadata::is_file);
        let id = metadata.as_ref().and_then(|m| self.file_id(&on_disk, m));
        let size = metadata.as_ref().map_or(0, std::fs::Metadata::len);
        let reads = metadata.is_some()
            && list.iter().any(|words| {
                let has_id = !words.object_id.is_empty();
                !words.is_at(path)
                    && (words.size == size || (has_id && crate::text_files::is_markdown_text(path)))
            });
        let bytes = reads.then(|| self.read_file(path, MAX_NOTE).ok()).flatten();
        let (object_id, revision) = bytes.map_or_else(Default::default, |(bytes, revision)| {
            // Files without a word are alike and don't come from each other.
            let speaks = |byte: &u8| byte.is_ascii_alphanumeric() || !byte.is_ascii();
            let revision = bytes.iter().any(speaks).then_some(revision);
            (note_id(path, &bytes), revision)
        });
        let entries = list.iter().enumerate();
        entries
            .filter(|(_, words)| {
                words.is_at(path)
                    || (id.is_some() && words.file_id == id)
                    || revision.as_ref() == Some(&words.revision)
                    || (!object_id.is_empty() && words.object_id == object_id)
            })
            .map(|(at, _)| at)
            .collect()
    }

    /// Notes in `words` what the file at its path is now.
    fn stamp(&self, words: &mut TypedWords) {
        let on_disk = self.root.join(&words.path);
        let metadata = std::fs::symlink_metadata(&on_disk).ok();
        let Some(metadata) = metadata.filter(std::fs::Metadata::is_file) else {
            return;
        };
        words.file_id = self.file_id(&on_disk, &metadata);
        if let Ok((bytes, revision)) = self.read_file(&words.path, MAX_NOTE) {
            words.object_id = note_id(&words.path, &bytes);
            words.revision = revision;
            words.size = bytes.len() as u64;
        }
    }

    fn is_file_at(&self, path: &str) -> bool {
        std::fs::symlink_metadata(self.root.join(path)).is_ok_and(|m| m.is_file())
    }

    /// Marks the file at `path` with what a run read.
    fn mark_read(&self, path: &str, read: &[Source]) -> Result<()> {
        let name = path.rsplit('/').next().unwrap_or(path);
        self.keep_here(parent(path), name, None, read)
    }

    fn typed_list<'a>(&self, known: &'a mut Option<Vec<TypedWords>>) -> Result<&'a [TypedWords]> {
        if known.is_none() {
            *known = Some(match std::fs::read(self.root.join(TYPED_FILE)) {
                Ok(bytes) => serde_json::from_slice(&bytes).map_err(damaged)?,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
                Err(error) => return Err(damaged(error)),
            });
        }
        Ok(known.as_deref().unwrap_or_default())
    }

    fn keep_typed(&self, known: &mut Option<Vec<TypedWords>>, list: Vec<TypedWords>) -> Result<()> {
        if known.as_ref() == Some(&list) {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&list).map_err(|_| {
            let message = "The list of typed words couldn't be written";
            CoreError::validation("typed_words_unwritten", message, OPERATION)
        })?;
        create_folders_in(&self.root, &self.root.join(".noura"), OPERATION)?;
        atomic_write(&self.root, Path::new(TYPED_FILE), &bytes, OPERATION)?;
        *known = Some(list);
        Ok(())
    }
}

/// The list doesn't read, for `error`. Sync goes on once you answered for the
/// files that wait because of it.
fn damaged(error: impl std::fmt::Display) -> CoreError {
    tracing::warn!(%error, "the list of typed words is damaged");
    let message =
        "Check the files that wait for you in Settings > Sync & Account so syncing can continue.";
    CoreError::validation("typed_words_damaged", message, OPERATION)
}

fn unix_seconds() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |since| since.as_secs())
}

/// Puts `words`, whose file went away at `now`, on `list`, once for each
/// file.
fn went(list: &mut Vec<TypedWords>, words: TypedWords, now: u64) {
    let known =
        words.file_id.is_some() || !(words.revision.is_empty() && words.object_id.is_empty());
    if !known || (words.sources.is_empty() && words.read.is_empty()) {
        return;
    }
    let same = |other: &&mut TypedWords| {
        other.gone.is_some()
            && other.file_id == words.file_id
            && other.object_id == words.object_id
            && other.revision == words.revision
    };
    if let Some(other) = list.iter_mut().find(same) {
        merge_sources(&mut other.sources, &words.sources);
        merge_sources(&mut other.read, &words.read);
        other.gone = Some(now);
        return;
    }
    let there = |other: &&TypedWords| other.gone.is_some() && other.path == words.path;
    if list.iter().filter(there).count() >= MOST_GONE {
        let oldest = list.iter().filter(there).map(|other| other.gone).min();
        let at = list
            .iter()
            .position(|other| there(&other) && Some(other.gone) == oldest);
        at.map(|at| list.remove(at));
    }
    list.push(TypedWords {
        gone: Some(now),
        ..words
    });
}

/// The stable ID in the note `bytes`, or empty.
fn note_id(path: &str, bytes: &[u8]) -> String {
    if !crate::text_files::is_markdown_text(path) {
        return String::new();
    }
    match markdown::parse_markdown(path, bytes) {
        ParsedMarkdown::Managed(object) => object.id,
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOMAIN: &str = "11111111111111111111111111111111";
    const NOTE: &str = "---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8s\ntype: note\n---\nmine\n";

    fn person(account: &str) -> Person {
        Person {
            account: account.to_owned(),
            label: account.to_owned(),
        }
    }

    fn open(root: &Path, data: &Path) -> WorkspaceEngine {
        let engine = WorkspaceEngine::open_or_initialize_with_app_data(root, None, data).unwrap();
        engine.set_sync_people(
            true,
            Some("me".to_owned()),
            vec![person("me"), person("them")],
            vec![(DOMAIN.to_owned(), vec![person("me")])],
        );
        engine
    }

    fn typed_in() -> [Source; 1] {
        [Source {
            path: "Private/Pay.md".to_owned(),
            domain: DOMAIN.to_owned(),
            waits: None,
        }]
    }

    /// Saves `body` over what `Pay.md` holds, typed in the private folder.
    fn save(engine: &WorkspaceEngine, base: &str, body: &str) -> RawSaveResult {
        let input = RawSaveInput {
            relative_path: "Pay.md".to_owned(),
            base_revision: markdown::revision(base.as_bytes()),
            base_body: base.to_owned(),
            local_body: body.to_owned(),
        };
        engine.save_typed_markdown(input, &typed_in()).unwrap()
    }

    #[test]
    fn the_words_wait_under_any_name_until_you_answer() {
        for body in [NOTE, "mine\n"] {
            let folder = tempfile::tempdir().unwrap();
            let data = tempfile::tempdir().unwrap();
            let root = folder.path();
            std::fs::write(root.join("Pay.md"), "old\n").unwrap();
            let engine = open(root, data.path());
            save(&engine, "old\n", body);
            assert!(engine.synced_typed_here("Pay.md"));
            assert_eq!(engine.sources_of("Pay.md"), typed_in());

            // A copy waits too, and an answer for it leaves the first one.
            std::fs::copy(root.join("Pay.md"), root.join("Copy.md")).unwrap();
            assert!(engine.synced_typed_here("Copy.md"));
            engine.follow_waiting("Copy.md").unwrap();
            engine.forget_typed("Copy.md").unwrap();
            assert!(engine.synced_typed_here("Pay.md"));
            std::fs::remove_file(root.join("Copy.md")).unwrap();

            // Renamed while Noura is closed, then written anew elsewhere.
            drop(engine);
            std::fs::rename(root.join("Pay.md"), root.join("Else.md")).unwrap();
            let engine = open(root, data.path());
            assert!(engine.synced_typed_here("Else.md"));
            std::fs::remove_file(root.join("Else.md")).unwrap();
            std::fs::write(root.join("Third.md"), body).unwrap();
            assert!(engine.synced_typed_here("Third.md"));
            let files = engine.synced_listing().unwrap().files;
            engine.settle_typed(&files, |_| false).unwrap();
            assert!(engine.synced_typed_here("Third.md"));

            engine.forget_typed("Third.md").unwrap();
            assert!(!engine.synced_typed_here("Third.md"));
        }
    }

    /// Noura changes the bytes of a waiting note, and another app renames it
    /// before sync looks.
    #[test]
    fn the_list_follows_what_noura_writes_in_the_note() {
        for how in ["links", "a run"] {
            let folder = tempfile::tempdir().unwrap();
            let data = tempfile::tempdir().unwrap();
            let root = folder.path();
            std::fs::write(root.join("Pay.md"), "old\n").unwrap();
            std::fs::write(root.join("Plan.md"), "plan\n").unwrap();
            let engine = open(root, data.path());
            engine.reconcile().unwrap();
            save(&engine, "old\n", "mine [[Plan]]\n");
            if how == "links" {
                engine.move_file("Plan.md", "Later.md").unwrap();
            } else {
                let revision = markdown::revision(b"mine [[Plan]]\n");
                let text = "mine [[Later]]\n";
                engine
                    .write_text_checked("Pay.md", text, Some(&revision))
                    .unwrap();
            }
            let now = std::fs::read_to_string(root.join("Pay.md")).unwrap();
            assert_eq!(now, "mine [[Later]]\n", "{how}");
            std::fs::rename(root.join("Pay.md"), root.join("Else.md")).unwrap();
            assert!(engine.synced_typed_here("Else.md"), "{how}");
        }
    }

    /// Noura moves a waiting file or its folder, and another app writes in
    /// it before sync looks. On a drive without file IDs, only the move
    /// tells which file it is.
    #[test]
    fn the_list_goes_along_when_noura_moves_the_note() {
        for (from, to) in [("In/Pay.md", "Else.md"), ("In", "Out")] {
            let folder = tempfile::tempdir().unwrap();
            let data = tempfile::tempdir().unwrap();
            let root = folder.path();
            std::fs::create_dir(root.join("In")).unwrap();
            std::fs::write(root.join("In/Pay.md"), "old\n").unwrap();
            let engine = open(root, data.path());
            engine.stand_in_file_ids(Some(crate::StandIn::Never));
            let input = RawSaveInput {
                relative_path: "In/Pay.md".to_owned(),
                base_revision: markdown::revision(b"old\n"),
                base_body: "old\n".to_owned(),
                local_body: "mine\n".to_owned(),
            };
            engine.save_typed_markdown(input, &typed_in()).unwrap();
            engine.keep_file_here("In/Pay.md", &typed_in()).unwrap();
            let now = if from == "In" {
                engine.move_folder(from, to).unwrap();
                "Out/Pay.md"
            } else {
                engine.move_file(from, to).unwrap();
                to
            };
            std::fs::write(root.join(now), "mine and more\n").unwrap();
            assert!(engine.synced_typed_here(now), "{now}: what you typed");
            assert!(engine.stays_here(now), "{now}: what a run read");
        }
    }

    /// On a drive without file IDs, the note gets another name while Noura is
    /// closed, and a new file takes the old one.
    #[test]
    fn a_new_file_at_the_old_name_hides_nothing() {
        for body in [NOTE, "mine\n"] {
            let folder = tempfile::tempdir().unwrap();
            let data = tempfile::tempdir().unwrap();
            let root = folder.path();
            std::fs::write(root.join("Pay.md"), "old\n").unwrap();
            let engine = open(root, data.path());
            engine.stand_in_file_ids(Some(crate::StandIn::Never));
            save(&engine, "old\n", body);
            drop(engine);
            std::fs::rename(root.join("Pay.md"), root.join("Else.md")).unwrap();
            std::fs::write(root.join("Pay.md"), "new\n").unwrap();
            let engine = open(root, data.path());
            engine.stand_in_file_ids(Some(crate::StandIn::Never));
            assert!(engine.synced_typed_here("Else.md"));
            let files = engine.synced_listing().unwrap().files;
            engine.settle_typed(&files, |_| false).unwrap();
            assert!(engine.synced_typed_here("Else.md"));
        }
    }

    #[test]
    fn a_list_that_does_not_parse_counts_as_unread_and_stays() {
        let folder = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("Pay.md"), "old\n").unwrap();
        let engine = open(folder.path(), data.path());
        let list = folder.path().join(TYPED_FILE);
        std::fs::create_dir_all(list.parent().unwrap()).unwrap();
        std::fs::write(&list, b"[{").unwrap();
        assert!(engine.has_typed().is_err(), "sync stops");
        let input = RawSaveInput {
            relative_path: "Pay.md".to_owned(),
            base_revision: markdown::revision(b"old\n"),
            base_body: "old\n".to_owned(),
            local_body: "mine\n".to_owned(),
        };
        assert!(engine.save_typed_markdown(input, &typed_in()).is_err());
        assert_eq!(std::fs::read(&list).unwrap(), b"[{");
        std::fs::write(&list, b"[]").unwrap();
        assert!(!engine.has_typed().unwrap(), "it reads again");
        save(&engine, "old\n", "mine\n");
        assert!(engine.synced_typed_here("Pay.md"));
    }

    /// A look finds the workspace as it is.
    fn look(engine: &WorkspaceEngine, synced: &str) {
        let files = engine.synced_listing().unwrap().files;
        let synced = markdown::revision(synced.as_bytes());
        engine.settle_typed(&files, |at| at == synced).unwrap();
    }

    /// A waiting note goes away and comes back, and another file takes its
    /// name meanwhile.
    #[test]
    fn a_file_that_is_gone_waits_when_it_comes_back() {
        for ids in [true, false] {
            for body in [NOTE, "mine\n"] {
                let folder = tempfile::tempdir().unwrap();
                let data = tempfile::tempdir().unwrap();
                let root = folder.path();
                std::fs::write(root.join("Pay.md"), "old\n").unwrap();
                let engine = open(root, data.path());
                if !ids {
                    engine.stand_in_file_ids(Some(crate::StandIn::Never));
                }
                save(&engine, "old\n", body);
                let list = || std::fs::read_to_string(root.join(TYPED_FILE)).unwrap();
                let entries = || list().matches("\"path\":\"Pay.md\",\"file_id\"").count();
                for round in 0..3 {
                    let away = data.path().join("away.md");
                    std::fs::rename(root.join("Pay.md"), &away).unwrap();
                    look(&engine, "");
                    look(&engine, "");
                    assert_eq!(entries(), 1, "round {round}: once for each file");
                    std::fs::write(root.join("Pay.md"), "another\n").unwrap();
                    assert!(!engine.synced_typed_here("Pay.md"), "another file");
                    engine.follow_waiting("Pay.md").unwrap();
                    look(&engine, "");
                    assert!(!engine.synced_typed_here("Pay.md"), "another file");
                    std::fs::rename(&away, root.join("Else.md")).unwrap();
                    assert!(engine.synced_typed_here("Else.md"), "it's back");
                    std::fs::rename(root.join("Else.md"), root.join("Pay.md")).unwrap();
                    engine.follow_waiting("Pay.md").unwrap();
                }
                engine.forget_typed("Pay.md").unwrap();
                assert_eq!(list(), "[]", "your yes ends all of it");
            }
        }
    }

    /// Another app edits a waiting note, or puts another file in its place,
    /// between two looks. Each text that waited there does so when it comes
    /// back, for as many as the list keeps.
    #[test]
    fn what_a_waiting_file_held_waits_when_it_comes_back() {
        for ids in [true, false] {
            let folder = tempfile::tempdir().unwrap();
            let data = tempfile::tempdir().unwrap();
            let root = folder.path();
            std::fs::write(root.join("Pay.md"), "old\n").unwrap();
            let engine = open(root, data.path());
            if !ids {
                engine.stand_in_file_ids(Some(crate::StandIn::Never));
            }
            save(&engine, "old\n", "mine\n");
            std::fs::write(root.join("Pay.md"), "mine, edited\n").unwrap();
            look(&engine, "");
            std::fs::write(root.join("Back.md"), "mine\n").unwrap();
            assert!(engine.synced_typed_here("Back.md"), "IDs {ids}: a backup");
            std::fs::write(root.join("New.md"), "another\n").unwrap();
            std::fs::rename(root.join("New.md"), root.join("Pay.md")).unwrap();
            look(&engine, "");
            std::fs::write(root.join("Back.md"), "mine, edited\n").unwrap();
            assert!(engine.synced_typed_here("Back.md"), "IDs {ids}");
            std::fs::remove_file(root.join("Back.md")).unwrap();
            for at in 0..2 * MOST_GONE {
                std::fs::write(root.join("New.md"), format!("save {at}\n")).unwrap();
                std::fs::rename(root.join("New.md"), root.join("Pay.md")).unwrap();
                look(&engine, "");
            }
            let count = engine.typed.lock().unwrap().as_ref().unwrap().len();
            assert_eq!(count, MOST_GONE + 1, "IDs {ids}");
            let last = format!("save {}\n", 2 * MOST_GONE - 2);
            std::fs::write(root.join("Back.md"), last).unwrap();
            assert!(engine.synced_typed_here("Back.md"), "IDs {ids}: the newest");
        }
    }

    /// What goes to the trash as you answered waits when it comes back.
    #[test]
    fn a_no_ends_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let root = folder.path();
        std::fs::write(root.join("Pay.md"), "old\n").unwrap();
        let engine = open(root, data.path());
        save(&engine, "old\n", NOTE);
        engine.keep_file_here("Pay.md", &typed_in()).unwrap();
        engine.note_trashed("Pay.md", &[]).unwrap();
        engine.forget_here("", "Pay.md").unwrap();
        std::fs::remove_file(root.join("Pay.md")).unwrap();
        // The synced version comes back in its place, and you edit it.
        let synced = NOTE.replace("mine", "ours");
        let absent = SyncedExpect::Absent;
        engine
            .write_synced("Pay.md", synced.as_bytes(), &absent)
            .unwrap();
        let edited = NOTE.replace("mine", "ours too");
        std::fs::write(root.join("Pay.md"), edited).unwrap();
        assert!(engine.synced_waiting("Pay.md").is_empty());
        std::fs::write(root.join("Back.md"), NOTE).unwrap();
        let back = engine.synced_waiting("Back.md");
        assert_eq!(
            (back.typed, back.read),
            (typed_in().into(), typed_in().into())
        );
    }

    #[test]
    fn a_file_that_is_gone_leaves_the_list_in_the_end() {
        for how in ["synced", "old", "neither"] {
            let folder = tempfile::tempdir().unwrap();
            let data = tempfile::tempdir().unwrap();
            let root = folder.path();
            std::fs::write(root.join("Pay.md"), "old\n").unwrap();
            let engine = open(root, data.path());
            save(&engine, "old\n", "mine\n");
            std::fs::remove_file(root.join("Pay.md")).unwrap();
            look(&engine, "");
            let age = |engine: &WorkspaceEngine, seconds: u64| {
                let mut known = engine.typed.lock().unwrap();
                let words = known.as_mut().and_then(|list| list.first_mut());
                let gone = words.and_then(|words| words.gone.as_mut()).unwrap();
                *gone = unix_seconds() - seconds;
            };
            age(&engine, GONE_KEPT_FOR - 60);
            look(&engine, "");
            assert!(engine.has_typed().unwrap(), "{how}: the last day");
            // One like it starts the days again.
            std::fs::write(root.join("Like.md"), "mine\n").unwrap();
            engine.follow_waiting("Like.md").unwrap();
            engine.typed.lock().unwrap().as_mut().unwrap().pop();
            std::fs::remove_file(root.join("Like.md")).unwrap();
            let gone = engine.typed.lock().unwrap().as_ref().unwrap()[0].gone;
            assert!(gone.unwrap() + 60 > unix_seconds(), "{how}: anew");
            if how == "old" {
                age(&engine, GONE_KEPT_FOR + 60);
            }
            look(&engine, if how == "synced" { "mine\n" } else { "" });
            assert_eq!(engine.has_typed().unwrap(), how == "neither", "{how}");
        }
    }

    #[test]
    fn without_the_list_only_such_words_stay_out_of_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("Pay.md"), "old\n").unwrap();
        let engine = open(folder.path(), data.path());
        // A folder in its place can't be read as a list.
        std::fs::create_dir_all(folder.path().join(TYPED_FILE)).unwrap();
        let input = |base: &str, body: &str| RawSaveInput {
            relative_path: "Pay.md".to_owned(),
            base_revision: markdown::revision(base.as_bytes()),
            base_body: base.to_owned(),
            local_body: body.to_owned(),
        };
        engine.save_raw_markdown(input("old\n", "new\n")).unwrap();
        let refused = engine.save_typed_markdown(input("new\n", "mine\n"), &typed_in());
        assert!(refused.is_err());
        assert!(engine.has_typed().is_err(), "sync stops");
        let file = std::fs::read_to_string(folder.path().join("Pay.md")).unwrap();
        assert_eq!(file, "new\n");
    }

    #[test]
    fn an_answer_covers_only_the_bytes_that_synced() {
        let folder = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("Pay.md"), "old\n").unwrap();
        let engine = open(folder.path(), data.path());
        save(&engine, "old\n", "mine\n");
        engine.keep_file_here("Pay.md", &typed_in()).unwrap();
        let asked = engine.synced_waiting("Pay.md");
        let synced = markdown::revision(b"mine\n");
        // A run writes again before the answer settles.
        std::fs::write(folder.path().join("Pay.md"), "a run\n").unwrap();
        engine.answered_here("Pay.md", &synced, &asked).unwrap();
        assert!(engine.synced_typed_here("Pay.md"));
        assert!(engine.stays_here("Pay.md"));

        let synced = markdown::revision(b"a run\n");
        engine.answered_here("Pay.md", &synced, &asked).unwrap();
        assert!(!engine.synced_typed_here("Pay.md"));
        assert!(!engine.stays_here("Pay.md"));
    }

    #[test]
    fn a_conflict_leaves_what_a_run_marked() {
        let folder = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("Pay.md"), "a run\n").unwrap();
        let engine = open(folder.path(), data.path());
        engine.keep_file_here("Pay.md", &typed_in()).unwrap();
        let result = save(&engine, "old\n", "mine\n");
        assert!(matches!(result, RawSaveResult::Conflict { .. }));
        assert!(!engine.synced_typed_here("Pay.md"), "nothing was written");
        assert!(engine.stays_here("Pay.md"), "the run's mark stays");
    }
}

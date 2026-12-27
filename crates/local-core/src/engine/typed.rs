//! Words you typed in a restricted folder that a window saved where more
//! people read (docs/workspace-format/sync-v2.md §9): someone moved the note
//! before the save. The file that holds them waits for your answer.
//!
//! This list covers the time until sync looks at the file and holds it in
//! its journal, and a lost journal. It knows the file by its path, its file
//! ID, its note's stable ID or its exact bytes, so the words wait under any
//! name. An entry goes to disk in the same step as the text, and your answer
//! takes it away. What an AI run read is another matter: see `here`.

use std::sync::PoisonError;

use super::*;

const OPERATION: &str = "typed_words";

/// The list, which never syncs.
const TYPED_FILE: &str = ".noura/typed-words.json";

/// The largest note read to tell which one it is.
const MAX_NOTE: u64 = 16 << 20;

/// A file that holds such words.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct TypedWords {
    path: String,
    #[serde(default)]
    file_id: Option<u64>,
    /// The note's stable ID, or empty.
    #[serde(default)]
    object_id: String,
    revision: String,
    /// The restricted folders you typed them in.
    sources: Vec<Source>,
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
        let fewer: Vec<Source> = fewer.cloned().collect();
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let mut list = match self.typed_list(&mut known) {
            Ok(list) => list.to_vec(),
            // Any other text can go in without the list.
            Err(_) if fewer.is_empty() => return Ok(false),
            Err(error) => return Err(error),
        };
        let earlier = self.typed_at(&list, path);
        let mut sources = earlier.map_or_else(Vec::new, |at| list.remove(at).sources);
        merge_sources(&mut sources, &fewer);
        if sources.is_empty() {
            return Ok(false);
        }
        list.push(TypedWords {
            path: path.to_owned(),
            file_id: None,
            object_id: note_id(path, bytes),
            revision: markdown::revision(bytes),
            sources,
        });
        self.keep_typed(&mut known, list)?;
        Ok(true)
    }

    /// Notes the file ID that the file at `path` has since the write.
    pub(super) fn wrote_typed(&self, path: &str) {
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(mut list) = known.clone() else {
            return;
        };
        let id = self.file_id_at(path);
        if let Some(words) = list.iter_mut().find(|words| words.path == path) {
            words.file_id = id;
            if let Err(error) = self.keep_typed(&mut known, list) {
                tracing::warn!(code = %error.code, "a file's ID wasn't noted");
            }
        }
    }

    /// Whether the list has any file. While the list can't be read, sync
    /// can't tell what waits, so it stops at this error.
    pub fn has_typed(&self) -> Result<bool> {
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(!self.typed_list(&mut known)?.is_empty())
    }

    /// Whether the file at `path`, as sync names it, holds such words that
    /// you haven't answered for.
    pub fn synced_typed_here(&self, path: &str) -> bool {
        let path = self.sync_local_path(path);
        let sources = self.typed_sources(&path);
        sources
            .iter()
            .any(|source| self.reaches_more(source, &path))
    }

    /// The restricted folders whose words the file at `path` holds that way.
    pub(super) fn typed_sources(&self, path: &str) -> Vec<Source> {
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let list = match self.typed_list(&mut known) {
            Ok(list) => list,
            Err(error) => {
                tracing::warn!(code = %error.code, "the list of typed words didn't open");
                return Vec::new();
            }
        };
        let at = self.typed_at(list, path);
        at.map_or_else(Vec::new, |at| list[at].sources.clone())
    }

    /// Takes the file at `path`, as sync names it, off the list: you
    /// answered, or the words went to the trash.
    pub fn forget_typed(&self, path: &str) -> Result<()> {
        let path = self.sync_local_path(path);
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let mut list = self.typed_list(&mut known)?.to_vec();
        let Some(at) = self.typed_at(&list, &path) else {
            return Ok(());
        };
        list.remove(at);
        self.keep_typed(&mut known, list)
    }

    /// Takes off the list what no file is any more, after sync looked at
    /// `files`, all that the workspace has, and holds in its journal what
    /// waits.
    pub fn settle_typed(&self, files: &[SyncedFile]) -> Result<()> {
        let mut known = self.typed.lock().unwrap_or_else(PoisonError::into_inner);
        let list = self.typed_list(&mut known)?.to_vec();
        let mut stays = Vec::new();
        for mut words in list.clone() {
            if !self.is_in_place(&words) {
                let one = std::slice::from_ref(&words);
                let mut paths = files.iter().map(|f| self.sync_local_path(&f.relative_path));
                let Some(now) = paths.find(|path| self.typed_at(one, path).is_some()) else {
                    continue;
                };
                words.file_id = self.file_id_at(&now);
                words.path = now;
            }
            stays.push(words);
        }
        if stays == list {
            return Ok(());
        }
        self.keep_typed(&mut known, stays)
    }

    /// The entry of the file at `path`: the one of that place, or one whose
    /// file left its own place and is this one now. A copy you make while
    /// the original stays is yours to share, as in sync.
    fn typed_at(&self, list: &[TypedWords], path: &str) -> Option<usize> {
        if let Some(at) = list.iter().position(|words| words.path == path) {
            return Some(at);
        }
        let gone = list.iter().enumerate();
        let gone: Vec<_> = gone.filter(|(_, words)| !self.is_in_place(words)).collect();
        if gone.is_empty() {
            return None;
        }
        let find = |same: &dyn Fn(&TypedWords) -> bool| {
            let mut gone = gone.iter();
            gone.find(|(_, words)| same(words)).map(|(at, _)| *at)
        };
        if let Some(id) = self.file_id_at(path)
            && let Some(at) = find(&|words| words.file_id == Some(id))
        {
            return Some(at);
        }
        let (bytes, revision) = self.read_file(path, MAX_NOTE).ok()?;
        let id = note_id(path, &bytes);
        find(&|words| words.revision == revision || (!id.is_empty() && words.object_id == id))
    }

    /// Whether the file of `words` is where the list has it, as far as its
    /// file ID tells.
    fn is_in_place(&self, words: &TypedWords) -> bool {
        match (self.file_id_at(&words.path), words.file_id) {
            (Some(now), Some(then)) => now == then,
            _ => std::fs::symlink_metadata(self.root.join(&words.path)).is_ok(),
        }
    }

    fn file_id_at(&self, path: &str) -> Option<u64> {
        let on_disk = self.root.join(path);
        let metadata = std::fs::symlink_metadata(&on_disk).ok();
        let metadata = metadata.filter(std::fs::Metadata::is_file)?;
        self.file_id(&on_disk, &metadata)
    }

    fn typed_list<'a>(&self, known: &'a mut Option<Vec<TypedWords>>) -> Result<&'a [TypedWords]> {
        if known.is_none() {
            *known = Some(match std::fs::read(self.root.join(TYPED_FILE)) {
                Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
                    tracing::warn!(%error, "the list of typed words didn't read");
                    Vec::new()
                }),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
                Err(error) => return Err(CoreError::io(error, OPERATION, Some(TYPED_FILE))),
            });
        }
        Ok(known.as_deref().unwrap_or_default())
    }

    fn keep_typed(&self, known: &mut Option<Vec<TypedWords>>, list: Vec<TypedWords>) -> Result<()> {
        let bytes = serde_json::to_vec(&list).map_err(|_| {
            let message = "The list of typed words couldn't be written";
            CoreError::validation("typed_words_unwritten", message, OPERATION)
        })?;
        create_folders(&self.root.join(".noura"), OPERATION)?;
        atomic_write(&self.root, Path::new(TYPED_FILE), &bytes, OPERATION)?;
        *known = Some(list);
        Ok(())
    }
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

            // A copy is yours to share while the original stays.
            std::fs::copy(root.join("Pay.md"), root.join("Copy.md")).unwrap();
            assert!(!engine.synced_typed_here("Copy.md"));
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
            engine.settle_typed(&files).unwrap();
            assert!(engine.synced_typed_here("Third.md"));

            engine.forget_typed("Third.md").unwrap();
            assert!(!engine.synced_typed_here("Third.md"));
        }
    }

    #[test]
    fn a_file_that_is_gone_leaves_the_list() {
        let folder = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("Pay.md"), "old\n").unwrap();
        let engine = open(folder.path(), data.path());
        save(&engine, "old\n", "mine\n");
        std::fs::remove_file(folder.path().join("Pay.md")).unwrap();
        let files = engine.synced_listing().unwrap().files;
        engine.settle_typed(&files).unwrap();
        std::fs::write(folder.path().join("Pay.md"), "another\n").unwrap();
        assert!(!engine.synced_typed_here("Pay.md"));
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
        let synced = markdown::revision(b"mine\n");
        // A run writes again before the answer settles.
        std::fs::write(folder.path().join("Pay.md"), "a run\n").unwrap();
        engine
            .answered_here("Pay.md", &synced, &typed_in())
            .unwrap();
        assert!(engine.synced_typed_here("Pay.md"));
        assert!(engine.stays_here("Pay.md"));

        let synced = markdown::revision(b"a run\n");
        engine
            .answered_here("Pay.md", &synced, &typed_in())
            .unwrap();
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

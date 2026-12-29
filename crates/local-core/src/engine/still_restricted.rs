//! Which restricted folder a file still belongs to
//! (docs/workspace-format/sync-v2.md §9). Someone can drag a file out of its
//! folder in any app. Until they confirm the move, only the folder's readers
//! have it, so where the file sits doesn't say who may read it.
//!
//! The sync journal knows, and tells the engine. The engine keeps a copy on
//! this device for the time before the journal opens, as when the file moved
//! while Noura was closed.

use super::here::FolderFacts;
use super::*;

const OPERATION: &str = "still_restricted";

/// The copy of what the journal said last. The next look replaces it.
const KEPT_FILE: &str = ".noura/restricted-files.json";

/// The largest note read for its ID.
const MAX_NOTE: u64 = 16 << 20;

/// A file of a restricted folder, as the sync journal has it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestrictedFile {
    /// The folder's domain, in hex.
    pub domain: String,
    /// The stable ID in it, or empty.
    #[serde(default)]
    pub object_id: String,
    pub path: String,
    #[serde(default)]
    pub file_id: Option<u64>,
    #[serde(default)]
    pub revision: String,
    #[serde(default)]
    pub size: u64,
    /// Whether it waits for your answer at `path`, outside its folder.
    #[serde(default)]
    pub waits: bool,
}

/// What the sync journal knows of the files of restricted folders.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestrictedFiles {
    /// Where each domain's folder is.
    pub folders: BTreeMap<String, String>,
    pub files: Vec<RestrictedFile>,
    /// More file IDs that a domain's files had.
    #[serde(default)]
    pub file_ids: BTreeMap<String, Vec<u64>>,
}

/// The same, ready to look files up in.
#[derive(Debug, Default)]
pub(crate) struct Known {
    list: RestrictedFiles,
    by_id: HashMap<u64, BTreeSet<String>>,
    waiting: HashMap<String, BTreeSet<String>>,
}

impl Known {
    fn new(list: RestrictedFiles) -> Self {
        let mut by_id: HashMap<u64, BTreeSet<String>> = HashMap::new();
        let mut waiting: HashMap<String, BTreeSet<String>> = HashMap::new();
        for file in &list.files {
            if let Some(id) = file.file_id {
                by_id.entry(id).or_default().insert(file.domain.clone());
            }
            if file.waits {
                let domains = waiting.entry(file.path.clone()).or_default();
                domains.insert(file.domain.clone());
            }
        }
        for (domain, ids) in &list.file_ids {
            for id in ids {
                by_id.entry(*id).or_default().insert(domain.clone());
            }
        }
        Self {
            list,
            by_id,
            waiting,
        }
    }

    pub(super) fn files(&self) -> &[RestrictedFile] {
        &self.list.files
    }

    /// Each domain with its folder.
    pub(super) fn folders(&self) -> impl Iterator<Item = (&String, &String)> {
        self.list.folders.iter()
    }

    pub(super) fn folder(&self, domain: &str) -> Option<String> {
        self.list.folders.get(domain).cloned()
    }

    /// What the copy on disk has to say. Saving a note changes neither its
    /// place nor its stable ID, so it doesn't write the copy again.
    fn to_keep(&self) -> (&BTreeMap<String, String>, Vec<RestrictedFile>) {
        let files = self.list.files.iter().cloned().map(|mut file| {
            if !file.object_id.is_empty() {
                file.revision.clear();
                file.size = 0;
                file.file_id = None;
            }
            file
        });
        (&self.list.folders, files.collect())
    }
}

impl WorkspaceEngine {
    /// Sets which files belong to a restricted folder, from the sync
    /// journal, whose paths are canonical.
    pub fn set_restricted_files(&self, mut list: RestrictedFiles) {
        for folder in list.folders.values_mut() {
            *folder = self.sync_local_path(folder);
        }
        for file in &mut list.files {
            file.path = self.sync_local_path(&file.path);
        }
        let before = self.restricted_files();
        let now = Arc::new(Known::new(list));
        self.know(now.clone());
        if before.to_keep() == now.to_keep() {
            return;
        }
        let written = serde_json::to_vec(&now.list)
            .map_err(|error| error.to_string())
            .and_then(|bytes| {
                create_folders_in(&self.root, &self.root.join(".noura"), OPERATION)
                    .and_then(|()| {
                        atomic_write(&self.root, Path::new(KEPT_FILE), &bytes, OPERATION)
                    })
                    .map_err(|error| error.code)
            });
        if let Err(error) = written {
            tracing::warn!(%error, "the list of restricted files wasn't saved");
        }
    }

    /// Counts what is about to be written at `path` as text of `domain`,
    /// until the journal says more.
    pub fn expect_restricted_at(&self, path: &str, domain: &str) {
        let mut list = self.restricted_files().list.clone();
        list.files.push(RestrictedFile {
            domain: domain.to_owned(),
            path: self.sync_local_path(path),
            waits: true,
            ..RestrictedFile::default()
        });
        self.know(Arc::new(Known::new(list)));
    }

    fn know(&self, known: Arc<Known>) {
        self.authorship
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .restricted = Some(known);
    }

    pub(super) fn restricted_files(&self) -> Arc<Known> {
        let mut state = self
            .authorship
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let known = state.restricted.get_or_insert_with(|| {
            let list = std::fs::read(self.root.join(KEPT_FILE))
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok());
            Arc::new(Known::new(list.unwrap_or_default()))
        });
        known.clone()
    }

    /// The restricted folders that the file at `path` left and still
    /// belongs to, since nobody confirmed yet that more people may read it.
    pub fn still_in(&self, path: &str) -> Vec<RestrictedObject> {
        let known = self.restricted_files();
        self.still_with(path, &mut FolderFacts::default())
            .into_iter()
            .map(|source| RestrictedObject {
                folder: known.folder(&source.domain),
                domain: source.domain,
            })
            .collect()
    }

    pub(super) fn still_with(&self, path: &str, facts: &mut FolderFacts) -> Vec<Source> {
        let known = facts
            .restricted
            .get_or_insert_with(|| self.restricted_files())
            .clone();
        if known.by_id.is_empty() && known.list.files.is_empty() {
            return Vec::new();
        }
        let at = self.root.join(path);
        let Some(metadata) = std::fs::symlink_metadata(&at)
            .ok()
            .filter(std::fs::Metadata::is_file)
        else {
            return Vec::new();
        };
        let mut domains = known.waiting.get(path).cloned().unwrap_or_default();
        let waits = !domains.is_empty();
        if let Some(id) = self.file_id(&at, &metadata) {
            domains.extend(known.by_id.get(&id).into_iter().flatten().cloned());
        }
        if domains.is_empty() {
            let gone = facts
                .gone
                .get_or_insert_with(|| self.gone_from_their_place(&known));
            domains = self.same_as_gone(path, &metadata, &known, gone);
        }
        if let Some(here) = self.domain_with(path, facts) {
            domains.remove(&here);
        }
        if domains.is_empty() {
            return Vec::new();
        }
        let revision = revision_of_file(&at, path, OPERATION).ok();
        if !waits
            && let Some(revision) = &revision
            && matches!(self.author_of(path, revision), AuthorRecord::Known { .. })
        {
            // What sync settled right there.
            return Vec::new();
        }
        domains
            .into_iter()
            .map(|domain| Source {
                path: path.to_owned(),
                domain,
                waits: revision.clone(),
            })
            .filter(|source| self.reaches_more(source, path))
            .collect()
    }

    /// The restricted files that aren't where the journal has them, by
    /// their place in its list. Only another file can be one of those.
    fn gone_from_their_place(&self, known: &Known) -> Vec<usize> {
        self.work
            .restricted_file_looks
            .fetch_add(1, Ordering::Relaxed);
        let files = known.files().iter().enumerate();
        files
            .filter(|(_, file)| {
                let at = self.root.join(&file.path);
                let Ok(metadata) = std::fs::symlink_metadata(&at) else {
                    return true;
                };
                let now = file.file_id.and_then(|_| self.file_id(&at, &metadata));
                now.is_some() && now != file.file_id
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// The domains of the files in `gone` that the file at `path` is, by
    /// its stable ID or its bytes. That also finds one that another app
    /// wrote anew, and one on a volume without lasting file IDs.
    fn same_as_gone(
        &self,
        path: &str,
        metadata: &std::fs::Metadata,
        known: &Known,
        gone: &[usize],
    ) -> BTreeSet<String> {
        let gone = || gone.iter().map(|index| &known.files()[*index]);
        let mut domains = BTreeSet::new();
        let note = path.len() > 3 && path.to_ascii_lowercase().ends_with(".md");
        if note
            && gone().any(|file| !file.object_id.is_empty())
            && let Some(id) = self.object_id_at(path)
        {
            let same = gone().filter(|file| file.object_id == id);
            domains.extend(same.map(|file| file.domain.clone()));
        }
        let size = metadata.len();
        if size > 0
            && gone().any(|file| file.size == size)
            && let Ok(revision) = revision_of_file(&self.root.join(path), path, OPERATION)
        {
            let same = gone().filter(|file| file.revision == revision);
            domains.extend(same.map(|file| file.domain.clone()));
        }
        domains
    }

    /// The stable ID in the note at `path`, if it holds an object.
    fn object_id_at(&self, path: &str) -> Option<String> {
        let (bytes, _) = self.read_file(path, MAX_NOTE).ok()?;
        match markdown::parse_markdown(path, &bytes) {
            ParsedMarkdown::Managed(object) => Some(object.id),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOMAIN: &str = "11111111111111111111111111111111";
    const NOTE: &[u8] =
        b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8s\ntype: note\n---\nThe raise is 4100.\n";

    fn person(account: &str) -> Person {
        Person {
            account: account.to_owned(),
            label: account.to_owned(),
        }
    }

    /// What the journal has of the file at `path`.
    fn journaled(engine: &WorkspaceEngine, path: &str, object_id: &str) -> RestrictedFile {
        let at = engine.root().join(path);
        let metadata = std::fs::symlink_metadata(&at).unwrap();
        RestrictedFile {
            domain: DOMAIN.to_owned(),
            object_id: object_id.to_owned(),
            path: path.to_owned(),
            file_id: engine.file_id(&at, &metadata),
            revision: revision_of_file(&at, path, OPERATION).unwrap(),
            size: metadata.len(),
            waits: false,
        }
    }

    fn workspace() -> (tempfile::TempDir, tempfile::TempDir, WorkspaceEngine) {
        let folder = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        std::fs::create_dir(folder.path().join("Pay")).unwrap();
        let write = |path: &str, bytes: &[u8]| std::fs::write(folder.path().join(path), bytes);
        write("Pay/.noura-domain", b"domain: EREREREREREREREREREREQ\n").unwrap();
        write("Pay/Raise.md", NOTE).unwrap();
        write("Pay/Prices.pdf", b"4100").unwrap();
        write("Open.md", b"# Open\n").unwrap();
        let engine =
            WorkspaceEngine::open_or_initialize_with_app_data(folder.path(), None, data.path())
                .unwrap();
        engine.want_file_ids(true);
        engine.set_restricted_files(RestrictedFiles {
            folders: BTreeMap::from([(DOMAIN.to_owned(), "Pay".to_owned())]),
            files: vec![
                journaled(&engine, "Pay/Raise.md", "note_01jd8x3k9q2m7v4c6b1n0p5r8s"),
                journaled(&engine, "Pay/Prices.pdf", ""),
            ],
            file_ids: BTreeMap::new(),
        });
        share(&engine);
        (folder, data, engine)
    }

    fn share(engine: &WorkspaceEngine) {
        engine.set_sync_people(
            true,
            Some("me".to_owned()),
            vec![person("me"), person("them")],
            vec![(DOMAIN.to_owned(), vec![person("me")])],
        );
    }

    fn check_moved(engine: &WorkspaceEngine) {
        for path in ["Raise.md", "Prices.pdf"] {
            let still = engine.still_in(path);
            assert_eq!(still.len(), 1, "{path}");
            assert_eq!(still[0].folder.as_deref(), Some("Pay"), "{path}");
            assert_eq!(engine.sources_of(path)[0].domain, DOMAIN, "{path}");
        }
        assert!(engine.still_in("Open.md").is_empty());
    }

    #[test]
    fn a_file_that_left_belongs_to_its_folder_however_it_moved() {
        for ids in [None, Some(StandIn::Never)] {
            let (folder, data, engine) = workspace();
            engine.stand_in_file_ids(ids);
            for name in ["Raise.md", "Prices.pdf"] {
                let from = folder.path().join("Pay").join(name);
                assert!(engine.still_in(&format!("Pay/{name}")).is_empty());
                std::fs::rename(from, folder.path().join(name)).unwrap();
            }
            check_moved(&engine);
            // Before the journal opens, the copy on disk says it.
            drop(engine);
            let engine = WorkspaceEngine::open_with_app_data(folder.path(), data.path()).unwrap();
            engine.stand_in_file_ids(ids);
            assert!(engine.may_restrict());
            check_moved(&engine);
        }
    }

    #[test]
    fn a_copy_you_make_while_the_file_stays_is_yours_to_share() {
        let (folder, _data, engine) = workspace();
        for name in ["Raise.md", "Prices.pdf"] {
            let from = folder.path().join("Pay").join(name);
            std::fs::copy(from, folder.path().join(name)).unwrap();
            assert!(engine.still_in(name).is_empty(), "{name}");
        }
    }

    #[test]
    fn a_source_that_waited_goes_once_its_text_synced() {
        let (folder, _data, engine) = workspace();
        std::fs::rename(
            folder.path().join("Pay/Prices.pdf"),
            folder.path().join("Prices.pdf"),
        )
        .unwrap();
        let first = engine.sources_of("Prices.pdf");
        std::fs::write(folder.path().join("Prices.pdf"), b"5200").unwrap();
        let second = engine.sources_of("Prices.pdf");
        for sources in [&first, &second] {
            engine
                .keep_here("Chats/one", WHOLE_FOLDER, None, sources)
                .unwrap();
        }
        let settle = |sources: &[Source]| {
            let synced = BTreeSet::from([sources[0].waits.clone().unwrap()]);
            engine
                .settle_sources("Chats/one", WHOLE_FOLDER, &synced)
                .unwrap();
        };
        settle(&second);
        assert!(
            engine.stays_here("Chats/one/chat.md"),
            "it read earlier words"
        );
        settle(&first);
        assert!(!engine.stays_here("Chats/one/chat.md"));
    }
}

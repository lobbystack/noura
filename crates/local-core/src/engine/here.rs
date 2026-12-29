//! What stays on this computer (docs/workspace-format/sync-v2.md §9). A
//! chat, a run or an Orb's memory that took in text from a restricted
//! folder can quote it, so its files don't sync to people who can't read
//! that folder.
//!
//! The mark is a hidden file, [`HERE_FILE`], in the folder that holds what
//! stays. It reaches the disk before the text does, and it moves with the
//! folder, so a crash, a lost index or a lost sync journal changes nothing.
//! It names the restricted folders the text came from, and sync asks for it
//! just before it seals a file.

use super::*;

const OPERATION: &str = "stays_here";

/// The hidden file that says which files of its folder stay here.
pub const HERE_FILE: &str = ".noura-here";

/// Every file of a folder, at any depth, as a chat's.
pub const WHOLE_FOLDER: &str = "*";

/// Where the marks of commands that work outside the sandbox live.
const LOOSE_FOLDER: &str = ".noura/here";

/// The file that makes a folder a restricted one.
const DOMAIN_FILE: &str = ".noura-domain";

/// The longest text looked at as a path.
const MAX_PATH: usize = 1024;

/// Text that came from a restricted folder.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Source {
    /// The file or the folder it was read from.
    pub path: String,
    /// The restricted folder's domain, in hex.
    pub domain: String,
    /// The revision that was read of a file that left the folder, while you
    /// hadn't said yet whether more people may read it. Once that revision
    /// syncs where the file is now, the source no longer counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits: Option<String>,
}

impl Source {
    /// Whether `other` says nothing that this one doesn't.
    fn covers(&self, other: &Source) -> bool {
        self.domain == other.domain
            && (self.waits.is_none() || (self.waits == other.waits && self.path == other.path))
    }
}

/// What a mark says about one file, or about its whole folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// Where its text came from: one entry for each domain, and one for each
    /// text of a file that waits outside it.
    #[serde(default)]
    pub sources: Vec<Source>,
    /// The domains whose text you chose to sync anyway.
    #[serde(default)]
    pub shared: BTreeSet<String>,
    /// The chat it belongs to, for a run's record and its approvals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
}

impl Kept {
    /// The sources you didn't choose to sync.
    pub fn unshared(&self) -> Vec<Source> {
        let mut sources = self.sources.clone();
        sources.retain(|source| !self.shared.contains(&source.domain));
        sources
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Mark {
    #[serde(default)]
    files: BTreeMap<String, Kept>,
}

/// Where a mark covers a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Covered {
    /// The folder that holds the mark.
    pub folder: String,
    /// The name of the file, or of the folder in that folder that holds it,
    /// or [`WHOLE_FOLDER`].
    pub name: String,
    pub kept: Kept,
}

/// A command that works in the workspace itself, where Noura can't see what
/// it reads. What changes until it ends stays here.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loose {
    #[serde(default)]
    pub sources: Vec<Source>,
    /// Whether it ended, so that one more look at every file is enough.
    #[serde(default)]
    pub ended: bool,
}

/// What is looked up once for many files, and forgotten with the pass over
/// them.
#[derive(Debug, Default)]
pub(super) struct FolderFacts {
    domains: HashMap<String, Option<String>>,
    marks: HashMap<String, Option<Mark>>,
    pub(super) restricted: Option<Arc<super::still_restricted::Known>>,
    pub(super) gone: Option<Vec<usize>>,
    folders: Option<Vec<Source>>,
}

pub(super) fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

pub(super) fn beside(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

/// Adds each of `more` that `sources` doesn't name yet.
pub fn merge_sources(sources: &mut Vec<Source>, more: &[Source]) -> bool {
    let before = sources.len();
    for source in more {
        if !sources.iter().any(|known| known.covers(source)) {
            sources.push(source.clone());
        }
    }
    sources.len() != before
}

impl WorkspaceEngine {
    /// Whether this workspace may hold a folder that fewer people read than
    /// the rest. Before sync says who reads what, any restricted folder
    /// counts.
    pub fn may_restrict(&self) -> bool {
        if self.workspace_syncs() {
            return self.has_private_folders();
        }
        *self.found_domains.get_or_init(|| {
            self.folders_with_domains()
                .map_or(true, |found| !found.is_empty())
        }) || !self.restricted_files().files().is_empty()
    }

    /// The folders that hold a [`DOMAIN_FILE`], with their domains.
    fn folders_with_domains(&self) -> Result<Vec<Source>> {
        self.work.restricted_looks.fetch_add(1, Ordering::Relaxed);
        let mut found = Vec::new();
        let mut look = |relative: String| {
            if let Some(domain) = self.domain_file(&relative) {
                found.push(Source {
                    path: relative,
                    domain,
                    waits: None,
                });
            }
        };
        for entry in index_walker(&self.root, &self.current_ignore())? {
            let Ok(entry) = entry else { continue };
            if entry.path() != self.root
                && entry.file_type().is_some_and(|kind| kind.is_dir())
                && let Ok(relative) = normalized_relative_path(&self.root, entry.path(), OPERATION)
            {
                look(relative);
            }
        }
        Ok(found)
    }

    fn domain_file(&self, folder: &str) -> Option<String> {
        let bytes = std::fs::read(self.root.join(folder).join(DOMAIN_FILE)).ok()?;
        sync_protocol::records::parse_marker(&bytes).map(|domain| domain.to_hex())
    }

    /// The restricted domain that the file or the folder at `path` sits in,
    /// by the nearest [`DOMAIN_FILE`] above it.
    pub fn domain_at(&self, path: &str) -> Option<String> {
        self.domain_with(path, &mut FolderFacts::default())
    }

    pub(super) fn domain_with(&self, path: &str, facts: &mut FolderFacts) -> Option<String> {
        let start = parent(path);
        let mut folder = start;
        let mut climbed = Vec::new();
        let domain = loop {
            if let Some(known) = facts.domains.get(folder) {
                break known.clone();
            }
            climbed.push(folder.to_owned());
            if let Some(domain) = self.domain_file(folder) {
                break Some(domain);
            }
            if folder.is_empty() {
                break None;
            }
            folder = parent(folder);
        };
        for folder in climbed {
            facts.domains.insert(folder, domain.clone());
        }
        domain
    }

    /// Whether someone who can read a file at `target` can't read the
    /// folder `source` names. Before this device knows who reads what, every
    /// place outside that folder counts.
    pub fn reaches_more(&self, source: &Source, target: &str) -> bool {
        self.readers_gained(source, target)
            .is_none_or(|gained| !gained.is_empty())
    }

    /// The people who can read a file at `target` and not the folder
    /// `source` names, or none when this device doesn't know yet.
    pub fn readers_gained(&self, source: &Source, target: &str) -> Option<Vec<Person>> {
        let target = self.domain_at(target);
        if target.as_deref() == Some(source.domain.as_str()) {
            return Some(Vec::new());
        }
        let before = self.domain_readers(Some(&source.domain));
        let after = self.domain_readers(target.as_deref());
        if before.is_empty() || after.is_empty() {
            return None;
        }
        Some(
            after
                .into_iter()
                .filter(|person| !before.iter().any(|known| known.account == person.account))
                .collect(),
        )
    }

    /// Where the text of the file at `path` came from: the restricted folder
    /// it sits in or still belongs to, and what its own mark names. Empty for any file that
    /// everyone here reads.
    pub fn sources_of(&self, path: &str) -> Vec<Source> {
        self.sources_with(path, &mut FolderFacts::default())
    }

    pub(super) fn sources_with(&self, path: &str, facts: &mut FolderFacts) -> Vec<Source> {
        if !self.may_restrict() {
            return Vec::new();
        }
        let Some(path) = plain_path(path) else {
            return Vec::new();
        };
        // A folder's own marker says who reads its name.
        let mut sources = Vec::new();
        if let Some(domain) = self.domain_with(&path, facts).or_else(|| {
            self.root
                .join(&path)
                .is_dir()
                .then(|| self.domain_file(&path))
                .flatten()
        }) {
            sources.push(Source {
                path: path.clone(),
                domain,
                waits: None,
            });
        }
        merge_sources(&mut sources, &self.still_with(&path, facts));
        let text = self.waiting_text(&path);
        merge_sources(&mut sources, &text.read);
        merge_sources(&mut sources, &text.typed);
        if text.unread {
            merge_sources(&mut sources, &self.known_restricted());
        }
        sources
    }

    /// The restricted folders that sync told of, each by its domain.
    pub(super) fn known_restricted(&self) -> Vec<Source> {
        let known = self.restricted_files();
        let folders = known.folders();
        folders
            .map(|(domain, folder)| Source {
                path: folder.clone(),
                domain: domain.clone(),
                waits: None,
            })
            .collect()
    }

    /// Every restricted folder, for what may have read any of them.
    pub fn restricted_folders(&self) -> Vec<Source> {
        if !self.may_restrict() {
            return Vec::new();
        }
        let mut sources = Vec::new();
        merge_sources(
            &mut sources,
            &self.folders_with_domains().unwrap_or_default(),
        );
        // A folder can be gone while a file that left it waits.
        let known = self.restricted_files();
        for file in known.files() {
            if !sources.iter().any(|source| source.domain == file.domain) {
                sources.push(Source {
                    path: known
                        .folder(&file.domain)
                        .unwrap_or_else(|| file.path.clone()),
                    domain: file.domain.clone(),
                    waits: None,
                });
            }
        }
        sources
    }

    /// The sources that the tool result or the arguments `value` name: every
    /// text in it that is the path of a restricted file.
    pub fn sources_in(&self, value: &serde_json::Value) -> Vec<Source> {
        self.sources_in_with(value, &mut FolderFacts::default())
    }

    fn sources_in_with(&self, value: &serde_json::Value, facts: &mut FolderFacts) -> Vec<Source> {
        if !self.may_restrict() {
            return Vec::new();
        }
        let mut sources = Vec::new();
        let mut left = vec![value];
        while let Some(value) = left.pop() {
            match value {
                serde_json::Value::String(text) => {
                    if text.len() <= MAX_PATH && !text.contains('\n') {
                        merge_sources(&mut sources, &self.sources_with(text, facts));
                    }
                }
                serde_json::Value::Array(items) => left.extend(items),
                serde_json::Value::Object(fields) => left.extend(fields.values()),
                _ => {}
            }
        }
        sources
    }

    /// The sources that the message `text` at `from` links to or names
    /// between backticks.
    pub fn sources_in_text(&self, from: Option<&str>, text: &str) -> Vec<Source> {
        self.sources_in_text_with(from, text, &mut FolderFacts::default())
    }

    fn sources_in_text_with(
        &self,
        from: Option<&str>,
        text: &str,
        facts: &mut FolderFacts,
    ) -> Vec<Source> {
        if !self.may_restrict() {
            return Vec::new();
        }
        let mut sources = Vec::new();
        for link in workspace_format::links::body_links(text) {
            if let Ok(Some(path)) = self.resolve_file(from, &text[link.target]) {
                merge_sources(&mut sources, &self.sources_with(&path, facts));
            }
        }
        for name in text.split('`').skip(1).step_by(2) {
            if name.len() <= MAX_PATH && !name.contains('\n') {
                merge_sources(&mut sources, &self.sources_with(name, facts));
            }
        }
        sources
    }

    /// The sources of one message of a chat. A command's result names the
    /// restricted folders it couldn't see; one without them may hold any.
    pub fn sources_of_message(
        &self,
        from: &str,
        kind: &ChatMessageKind,
        tool: Option<&str>,
        content: &str,
    ) -> Vec<Source> {
        self.sources_of_one(from, kind, tool, content, &mut FolderFacts::default())
    }

    /// [`Self::sources_of_message`] for one of many messages, which share
    /// `facts`.
    fn sources_of_one(
        &self,
        from: &str,
        kind: &ChatMessageKind,
        tool: Option<&str>,
        content: &str,
        facts: &mut FolderFacts,
    ) -> Vec<Source> {
        if !self.may_restrict() {
            return Vec::new();
        }
        match kind {
            ChatMessageKind::User => self.sources_in_text_with(Some(from), content, facts),
            ChatMessageKind::ToolResult => {
                let value: serde_json::Value =
                    serde_json::from_str(content).unwrap_or(serde_json::Value::Null);
                let mut sources = self.sources_in_with(&value, facts);
                if matches!(tool, Some("bash" | "bash_poll")) && value.get("output").is_some() {
                    let left_out: Vec<&str> = value
                        .get("left_out")
                        .and_then(serde_json::Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(serde_json::Value::as_str)
                        .collect();
                    let mut seen = facts
                        .folders
                        .get_or_insert_with(|| self.restricted_folders())
                        .clone();
                    seen.retain(|source| !left_out.contains(&source.domain.as_str()));
                    merge_sources(&mut sources, &seen);
                }
                sources
            }
            _ => Vec::new(),
        }
    }

    /// What the mark of the chat `id` says it took in, with what you chose
    /// to sync.
    pub fn chat_took_in(&self, id: &str) -> Vec<Source> {
        let folder = self.chat_folder(id).ok();
        let covered = folder.and_then(|folder| self.mark_over(&beside(&folder, "chat.md")));
        covered
            .map(|covered| covered.kept.sources)
            .unwrap_or_default()
    }

    /// What the messages of the chat `id` took in, for a chat that read a
    /// folder before it was restricted, or in an earlier Noura.
    pub fn sources_of_chat(&self, id: &str) -> Result<Vec<Source>> {
        if !self.may_restrict() {
            return Ok(Vec::new());
        }
        let read = self.read_chat(id)?;
        let marked = self.chat_took_in(id);
        let mut facts = FolderFacts::default();
        let mut sources = Vec::new();
        for message in &read.messages {
            merge_sources(
                &mut sources,
                &read_earlier(
                    self.sources_of_one(
                        &message.relative_path,
                        &message.kind,
                        message.tool_name.as_deref(),
                        &message.content,
                        &mut facts,
                    ),
                    &marked,
                    &message.content,
                ),
            );
        }
        Ok(sources)
    }

    /// Keep each chat here that took in text of a restricted folder. Sync
    /// asks once a folder becomes restricted, with every file it lists.
    pub fn keep_chats_that_read(&self, listed: &[String]) -> Result<()> {
        let files: BTreeSet<String> = listed
            .iter()
            .map(|path| self.sync_local_path(path))
            .collect();
        let mut facts = FolderFacts::default();
        for folder in files
            .iter()
            .filter_map(|path| path.strip_suffix("/chat.md"))
        {
            let mut sources = Vec::new();
            let marked = self
                .mark_over(&beside(folder, "chat.md"))
                .map(|covered| covered.kept.sources)
                .unwrap_or_default();
            let inside = format!("{folder}/");
            let within = files
                .range(inside.clone()..)
                .take_while(|path| path.starts_with(&inside));
            for path in within {
                let Ok(bytes) = std::fs::read(self.root.join(path)) else {
                    continue;
                };
                let Ok(message) = parse_chat_message(path, &bytes) else {
                    continue;
                };
                merge_sources(
                    &mut sources,
                    &read_earlier(
                        self.sources_of_one(
                            path,
                            &message.kind,
                            message.tool_name.as_deref(),
                            &message.content,
                            &mut facts,
                        ),
                        &marked,
                        &message.content,
                    ),
                );
            }
            self.keep_here(folder, WHOLE_FOLDER, None, &sources)?;
            // A later chat can name a file of this one.
            facts.marks.clear();
        }
        Ok(())
    }

    fn read_mark(&self, folder: &str) -> Option<Mark> {
        let path = self.root.join(beside(folder, HERE_FILE));
        match std::fs::read(path) {
            // One that can't be read keeps its whole folder here.
            Ok(bytes) => Some(serde_json::from_slice(&bytes).unwrap_or_else(|_| unreadable())),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                None
            }
            Err(_) => Some(unreadable()),
        }
    }

    /// The mark that covers the file at `path`: one that names the file, or
    /// the nearest one above it for a whole folder.
    pub fn mark_over(&self, path: &str) -> Option<Covered> {
        self.kept_with(path, &mut FolderFacts::default())
    }

    fn kept_with(&self, path: &str, facts: &mut FolderFacts) -> Option<Covered> {
        let mut rest = path;
        loop {
            let folder = parent(rest);
            let own = rest.rsplit('/').next().unwrap_or(rest);
            let mark = facts
                .marks
                .entry(folder.to_owned())
                .or_insert_with(|| self.read_mark(folder));
            let found = mark.as_ref().and_then(|mark| {
                let named = mark.files.get_key_value(own);
                named.or_else(|| mark.files.get_key_value(WHOLE_FOLDER))
            });
            if let Some((name, kept)) = found {
                return Some(Covered {
                    folder: folder.to_owned(),
                    name: name.clone(),
                    kept: kept.clone(),
                });
            }
            if folder.is_empty() {
                return None;
            }
            rest = folder;
        }
    }

    /// The mark that leaves the file at `path` on this computer: more
    /// people read the file than read what it took in. Who reads what
    /// counts as it is now, so a chat that moves into the folder it quotes
    /// syncs again.
    pub fn held_here(&self, path: &str) -> Option<Covered> {
        self.mark_over(path).filter(|covered| {
            let sources = covered.kept.unshared();
            sources.iter().any(|source| self.reaches_more(source, path))
        })
    }

    /// Whether sync leaves the file at `path` on this computer.
    pub fn stays_here(&self, path: &str) -> bool {
        self.held_here(path).is_some()
    }

    /// [`Self::held_here`], for the path sync names a file by.
    pub fn synced_held_here(&self, path: &str) -> Option<Covered> {
        self.held_here(&self.sync_local_path(path))
    }

    /// Note that `name` in `folder`, or all of it for [`WHOLE_FOLDER`], is
    /// about to take in text from `sources`, which belongs to `chat` for a
    /// run's record. Returns once the mark is on disk, so the text can
    /// follow.
    pub fn keep_here(
        &self,
        folder: &str,
        name: &str,
        chat: Option<&str>,
        sources: &[Source],
    ) -> Result<()> {
        if sources.is_empty() {
            return Ok(());
        }
        let _one = self
            .here
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut mark = self.read_mark(folder).unwrap_or_default();
        let kept = mark.files.entry(name.to_owned()).or_default();
        let before = kept.clone();
        merge_sources(&mut kept.sources, sources);
        if kept.chat.is_none() {
            kept.chat = chat.map(str::to_owned);
        }
        if *kept == before {
            return Ok(());
        }
        self.write_mark(folder, &mark)
    }

    /// Let sync have `name` in `folder`, as you asked. What it reads from
    /// another restricted folder later keeps it here again.
    pub fn sync_anyway(&self, folder: &str, name: &str) -> Result<()> {
        let _one = self
            .here
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(mut mark) = self.read_mark(folder) else {
            return Ok(());
        };
        let Some(kept) = mark.files.get_mut(name) else {
            return Ok(());
        };
        kept.shared
            .extend(kept.sources.iter().map(|source| source.domain.clone()));
        self.write_mark(folder, &mark)
    }

    /// Keep the file at `path` here when more people read it than read
    /// `sources`, before text from them goes into it. What you chose to
    /// sync there asks no more.
    pub fn keep_file_here(&self, path: &str, sources: &[Source]) -> Result<()> {
        let sources = &self.unshared_at(path, sources);
        if !sources.iter().any(|source| self.reaches_more(source, path)) {
            return Ok(());
        }
        let name = path.rsplit('/').next().unwrap_or(path);
        self.keep_here(parent(path), name, None, sources)?;
        if self.root.join(path).is_file() {
            self.note_read(path, None, sources)?;
        }
        Ok(())
    }

    /// Puts the mark of the file or the folder at `from` where it's about
    /// to be, at `to`. What you chose to sync to the readers of the place it
    /// leaves is that place's text by now. Returns whether there was a mark:
    /// then [`Self::left_mark`] comes after the move.
    pub(super) fn carry_mark(&self, from: &str, to: &str) -> Result<bool> {
        let _one = self
            .here
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let name = |path: &str| path.rsplit('/').next().unwrap_or_default().to_owned();
        let mark = self.read_mark(parent(from));
        let Some(mut kept) = mark.and_then(|mut mark| mark.files.remove(&name(from))) else {
            return Ok(false);
        };
        if self.domain_at(from) != self.domain_at(to) {
            kept.sources = kept.unshared();
            kept.shared.clear();
        }
        if !kept.sources.is_empty() {
            let mut there = self.read_mark(parent(to)).unwrap_or_default();
            let new = there.files.entry(name(to)).or_default();
            merge_sources(&mut new.sources, &kept.sources);
            new.shared.extend(kept.shared);
            new.chat = kept.chat;
            self.write_mark(parent(to), &there)?;
        }
        Ok(true)
    }

    /// Forgets the mark of what was at `path`, which moved with its mark or
    /// didn't move at all.
    pub(super) fn left_mark(&self, path: &str) {
        let name = path.rsplit('/').next().unwrap_or(path);
        if let Err(error) = self.forget_here(parent(path), name) {
            tracing::warn!(code = %error.code, "a mark stayed where its file was");
        }
    }

    /// Note that the run `run` of the chat `chat` takes in text from
    /// `sources`: the chat's folder, the run's `record` and what it asks
    /// you are marked, before any of them holds that text. A chat that has
    /// no file yet gets its mark with it.
    pub fn keep_run_here(
        &self,
        chat: &str,
        run: &str,
        record: Option<&str>,
        sources: &[Source],
    ) -> Result<()> {
        if sources.is_empty() {
            return Ok(());
        }
        let folder = match self.chat_folder(chat) {
            Ok(folder) => Some(folder),
            Err(error) if error.code == "chat_not_found" => None,
            Err(error) => return Err(error),
        };
        if let Some(folder) = &folder {
            self.keep_here(folder, WHOLE_FOLDER, None, sources)?;
        }
        let sources = &self.unshared_in(folder.as_deref(), sources);
        if let Some(record) = record
            && folder
                .as_ref()
                .is_none_or(|folder| !record.starts_with(&format!("{folder}/")))
        {
            let name = record.rsplit('/').next().unwrap_or(record);
            self.keep_here(parent(record), name, Some(chat), sources)?;
        }
        self.keep_here(
            workspace_format::grants::APPROVALS_FOLDER,
            run,
            Some(chat),
            sources,
        )
    }

    /// `sources` without those that you chose to sync in the file at `path`.
    pub(super) fn unshared_at(&self, path: &str, sources: &[Source]) -> Vec<Source> {
        let shared = self.mark_over(path).map(|covered| covered.kept.shared);
        let shared = shared.unwrap_or_default();
        let mut sources = sources.to_vec();
        sources.retain(|source| !shared.contains(&source.domain));
        sources
    }

    /// `sources` without those that you chose to sync with the chat in
    /// `folder`.
    pub(super) fn unshared_in(&self, folder: Option<&str>, sources: &[Source]) -> Vec<Source> {
        let mark = folder.and_then(|folder| self.read_mark(folder));
        let kept = mark.and_then(|mut mark| mark.files.remove(WHOLE_FOLDER));
        let shared = kept.map(|kept| kept.shared).unwrap_or_default();
        let mut sources = sources.to_vec();
        sources.retain(|source| !shared.contains(&source.domain));
        sources
    }

    /// Settles the question about the file at `path`, as sync names it, once
    /// its bytes of `revision` synced as you answered: the words you typed,
    /// and what a run read of `asked`. When something else went into the
    /// file since, it asks again. No write of this client comes in between.
    pub fn answered_here(&self, path: &str, revision: &str, asked: &WaitingText) -> Result<()> {
        let _guard = self.write_lock("answered_here")?;
        if self.hash_synced(path)?.as_deref() != Some(revision) {
            return Ok(());
        }
        self.settle_waiting(path, Some(asked))?;
        match self.synced_held_here(path) {
            // A chat's mark covers more than the file.
            Some(covered) if covered.name != WHOLE_FOLDER && covered.kept.chat.is_none() => {
                self.drop_sources(&covered.folder, &covered.name, |s| asked.read.contains(s))
            }
            _ => Ok(()),
        }
    }

    /// Forget the mark of the file `name` in `folder`, once its text went
    /// to the trash.
    pub fn forget_here(&self, folder: &str, name: &str) -> Result<()> {
        let _one = self
            .here
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(mut mark) = self.read_mark(folder) else {
            return Ok(());
        };
        if mark.files.remove(name).is_none() {
            return Ok(());
        }
        self.write_mark(folder, &mark)
    }

    /// Drops from the mark of `name` in `folder` what it read of files that
    /// waited for your answer, for each revision in `synced`: whoever reads
    /// the marked file has that text by now.
    pub fn settle_sources(
        &self,
        folder: &str,
        name: &str,
        synced: &BTreeSet<String>,
    ) -> Result<()> {
        self.drop_sources(folder, name, |source| {
            let read = source.waits.as_ref();
            read.is_some_and(|read| synced.contains(read))
        })
    }

    fn drop_sources(&self, folder: &str, name: &str, done: impl Fn(&Source) -> bool) -> Result<()> {
        let _one = self
            .here
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(mut mark) = self.read_mark(folder) else {
            return Ok(());
        };
        let Some(kept) = mark.files.get_mut(name) else {
            return Ok(());
        };
        kept.sources.retain(|source| !done(source));
        if kept.sources.is_empty() {
            mark.files.remove(name);
        }
        self.write_mark(folder, &mark)
    }

    /// Note that the plugin `plugin` read `paths`: what it says from now on
    /// may quote them, until it starts again.
    pub fn plugin_read<'a>(&self, plugin: &str, paths: impl IntoIterator<Item = &'a str>) {
        if !self.may_restrict() {
            return;
        }
        let mut facts = FolderFacts::default();
        let mut sources = Vec::new();
        for path in paths {
            merge_sources(&mut sources, &self.sources_with(path, &mut facts));
        }
        self.plugin_heard(plugin, &sources);
    }

    /// Note that the plugin `plugin` took in text from `sources`.
    pub fn plugin_heard(&self, plugin: &str, sources: &[Source]) {
        if sources.is_empty() {
            return;
        }
        let mut readers = self
            .plugin_reads
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        merge_sources(readers.entry(plugin.to_owned()).or_default(), sources);
    }

    /// What the plugin `plugin` read of the restricted folders since it
    /// started.
    pub fn plugin_sources(&self, plugin: &str) -> Vec<Source> {
        let readers = self
            .plugin_reads
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        readers.get(plugin).cloned().unwrap_or_default()
    }

    /// Forget what the plugin `plugin` read, as it starts again.
    pub fn forget_plugin_reads(&self, plugin: &str) {
        self.plugin_reads
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(plugin);
    }

    /// The title of the chat in `folder`, from its own file.
    pub fn chat_title_in(&self, folder: &str) -> Option<String> {
        let path = beside(folder, "chat.md");
        let bytes = std::fs::read(self.root.join(&path)).ok()?;
        Some(parse_chat(&path, &bytes).ok()?.title)
    }

    fn write_mark(&self, folder: &str, mark: &Mark) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(mark).map_err(|_| unwritten())?;
        let directory = self.root.join(folder);
        create_folders_in(&self.root, &directory, OPERATION)?;
        atomic_write(&directory, Path::new(HERE_FILE), &bytes, OPERATION)
    }

    /// Note that the run `run` starts a command that works in the workspace
    /// itself and may hold text from `sources`: until it ended and sync
    /// looked at every file once more, what changes stays here.
    pub fn begin_loose(&self, run: &str, sources: &[Source]) -> Result<()> {
        if sources.is_empty() {
            return Ok(());
        }
        let mut loose = self.loose_file(run)?.unwrap_or_default();
        merge_sources(&mut loose.sources, sources);
        loose.ended = false;
        self.notes_own.store(true, Ordering::SeqCst);
        self.write_loose(run, &loose)
    }

    /// Note that the run `run`'s last such command ended.
    pub fn end_loose(&self, run: &str) -> Result<()> {
        match self.loose_file(run)? {
            Some(mut loose) if !loose.ended => {
                loose.ended = true;
                self.write_loose(run, &loose)
            }
            _ => Ok(()),
        }
    }

    /// The commands that work in the workspace itself, or did since sync
    /// last looked at every file.
    pub fn loose(&self) -> Vec<(String, Loose)> {
        let Ok(entries) = std::fs::read_dir(self.root.join(LOOSE_FOLDER)) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_str()?.to_owned();
                let run = name.strip_suffix(".json")?.to_owned();
                let loose = self.loose_file(&run).ok()??;
                Some((run, loose))
            })
            .collect()
    }

    /// Forget the command of `run`, once sync looked at every file.
    pub fn forget_loose(&self, run: &str) {
        let path = self.root.join(LOOSE_FOLDER).join(format!("{run}.json"));
        if let Err(error) = std::fs::remove_file(path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%error, "a command's mark stayed");
        }
        if self.loose().is_empty() {
            self.notes_own.store(false, Ordering::SeqCst);
            self.own_revisions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clear();
        }
    }

    /// End what an earlier process left: its commands went with it.
    pub fn end_left_loose(&self) {
        for (run, _) in self.loose() {
            if let Err(error) = self.end_loose(&run) {
                tracing::warn!(code = %error.code, "a command's mark stayed open");
            }
        }
    }

    fn loose_file(&self, run: &str) -> Result<Option<Loose>> {
        let relative = format!("{LOOSE_FOLDER}/{run}.json");
        match std::fs::read(self.root.join(&relative)) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes).unwrap_or_else(|_| {
                Loose {
                    sources: vec![unknown()],
                    ended: true,
                }
            }))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(CoreError::io(error, OPERATION, Some(&relative))),
        }
    }

    fn write_loose(&self, run: &str, loose: &Loose) -> Result<()> {
        if !valid_object_id(run, workspace_format::orb::ORB_RUN_TYPE) {
            return Err(unwritten());
        }
        let bytes = serde_json::to_vec_pretty(loose).map_err(|_| unwritten())?;
        let directory = self.root.join(LOOSE_FOLDER);
        create_folders_in(&self.root, &directory, OPERATION)?;
        atomic_write(
            &directory,
            Path::new(&format!("{run}.json")),
            &bytes,
            OPERATION,
        )
    }

    /// Whether Noura itself last wrote the file at `path`, with `revision`,
    /// since this process opened the workspace.
    pub fn wrote_itself(&self, path: &str, revision: &str) -> bool {
        self.own_revisions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(path)
            .is_some_and(|known| known == revision)
    }
}

/// `sources`, found now in a message `content` from earlier, for a chat whose
/// mark names `marked`. The mark says which text the chat read. Without one,
/// only the message can, and a file that changed since may have held more
/// than what you confirm.
fn read_earlier(sources: Vec<Source>, marked: &[Source], content: &str) -> Vec<Source> {
    let named = |source: &Source| {
        marked.iter().any(|known| {
            known.waits.is_some() && known.path == source.path && known.domain == source.domain
        })
    };
    sources
        .into_iter()
        .filter(|source| source.waits.is_none() || !named(source))
        .map(|mut source| {
            source.waits = source.waits.filter(|read| content.contains(read.as_str()));
            source
        })
        .collect()
}

/// A source no reader is known for, so everything reaches more people.
fn unknown() -> Source {
    Source {
        path: "a restricted folder".to_owned(),
        domain: String::new(),
        waits: None,
    }
}

fn unreadable() -> Mark {
    Mark {
        files: BTreeMap::from([(
            WHOLE_FOLDER.to_owned(),
            Kept {
                sources: vec![unknown()],
                ..Kept::default()
            },
        )]),
    }
}

fn unwritten() -> CoreError {
    CoreError::validation(
        "mark_not_written",
        "Noura couldn't note that this stays on this computer",
        OPERATION,
    )
}

/// `path` as the workspace writes it, or none when it names no place in it.
/// Any kind of file counts, and a folder too.
fn plain_path(path: &str) -> Option<String> {
    let path = path.trim();
    if path.contains("://") || path.contains('\0') {
        return None;
    }
    let mut parts = Vec::new();
    for part in Path::new(path).components() {
        match part {
            std::path::Component::Normal(part) => parts.push(part.to_str()?),
            std::path::Component::CurDir => {}
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOMAIN: &str = "11111111111111111111111111111111";

    fn person(account: &str) -> Person {
        Person {
            account: account.to_owned(),
            label: account.to_owned(),
        }
    }

    fn workspace() -> (tempfile::TempDir, tempfile::TempDir, WorkspaceEngine) {
        let folder = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        std::fs::create_dir(folder.path().join("Private")).unwrap();
        std::fs::write(
            folder.path().join("Private/.noura-domain"),
            "domain: EREREREREREREREREREREQ\n",
        )
        .unwrap();
        std::fs::write(folder.path().join("Private/Pay.md"), "Pay\n").unwrap();
        let engine =
            WorkspaceEngine::open_or_initialize_with_app_data(folder.path(), None, data.path())
                .unwrap();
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

    #[test]
    fn a_mark_covers_its_folder_and_goes_along_when_it_moves() {
        let (folder, _data, engine) = workspace();
        share(&engine);
        let sources = engine.sources_of("Private/Pay.md");
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].domain, DOMAIN);
        engine
            .keep_here("Chats/plan--abc", WHOLE_FOLDER, None, &sources)
            .unwrap();
        assert!(engine.stays_here("Chats/plan--abc/messages/one.md"));
        assert!(!engine.stays_here("Chats/other/chat.md"));
        std::fs::rename(
            folder.path().join("Chats/plan--abc"),
            folder.path().join("Chats/renamed"),
        )
        .unwrap();
        assert!(engine.stays_here("Chats/renamed/chat.md"));
        // What it quotes counts for whoever reads it next.
        assert_eq!(engine.sources_of("Chats/renamed/chat.md"), sources);
    }

    #[test]
    fn any_file_in_a_restricted_folder_counts_and_so_does_the_folder() {
        let (_folder, _data, engine) = workspace();
        share(&engine);
        for path in [
            "Private",
            "Private/",
            "./Private/Pay.md",
            "Private/Pay.pdf",
            "Private/photo.png",
            "Private/data.csv",
            "Private/Deeper/no extension",
        ] {
            let sources = engine.sources_of(path);
            assert_eq!(sources.len(), 1, "{path}");
            assert_eq!(sources[0].domain, DOMAIN, "{path}");
            assert_eq!(engine.sources_in(&serde_json::json!([path])).len(), 1);
        }
        for path in [
            "",
            "Open.pdf",
            "../Private/Pay.md",
            "https://Private/Pay.md",
        ] {
            assert!(engine.sources_of(path).is_empty(), "{path}");
        }
    }

    #[test]
    fn the_same_readers_change_nothing() {
        let (_folder, _data, engine) = workspace();
        share(&engine);
        let sources = engine.sources_of("Private/Pay.md");
        engine
            .keep_here("Private/Chats/one", WHOLE_FOLDER, None, &sources)
            .unwrap();
        assert!(!engine.stays_here("Private/Chats/one/chat.md"));
        // Nor where every member reads the folder.
        engine.set_sync_people(
            true,
            Some("me".to_owned()),
            vec![person("me")],
            vec![(DOMAIN.to_owned(), vec![person("me")])],
        );
        assert!(engine.sources_of("Private/Pay.md").is_empty());
    }

    #[test]
    fn a_restricted_folder_counts_before_sync_names_its_readers() {
        let (_folder, _data, engine) = workspace();
        let sources = engine.sources_of("Private/Pay.md");
        assert!(engine.reaches_more(&sources[0], "Chats/one/chat.md"));
        assert!(!engine.reaches_more(&sources[0], "Private/Other.md"));
    }

    #[test]
    fn a_mark_that_cant_be_read_keeps_its_folder_here() {
        let (folder, _data, engine) = workspace();
        std::fs::create_dir_all(folder.path().join("Chats/one")).unwrap();
        std::fs::write(folder.path().join("Chats/one").join(HERE_FILE), b"{").unwrap();
        assert!(engine.stays_here("Chats/one/chat.md"));
    }

    #[test]
    fn sync_anyway_holds_for_the_folders_it_named() {
        let (_folder, _data, engine) = workspace();
        share(&engine);
        let sources = engine.sources_of("Private/Pay.md");
        let keep = |sources: &[Source]| {
            engine
                .keep_here("Orbs/A", "Memory.md", None, sources)
                .unwrap();
        };
        keep(&sources);
        assert!(engine.stays_here("Orbs/A/Memory.md"));
        assert!(!engine.stays_here("Orbs/A/A.md"));
        engine.sync_anyway("Orbs/A", "Memory.md").unwrap();
        keep(&sources);
        assert!(!engine.stays_here("Orbs/A/Memory.md"));
        keep(&[Source {
            path: "Board/Plan.md".to_owned(),
            domain: "2".repeat(32),
            waits: None,
        }]);
        assert!(engine.stays_here("Orbs/A/Memory.md"));
    }

    #[test]
    fn a_pass_over_chats_looks_for_the_folders_and_their_files_once() {
        let (folder, _data, engine) = workspace();
        share(&engine);
        std::fs::write(folder.path().join("Open.md"), "# Open\n").unwrap();
        engine.set_restricted_files(RestrictedFiles {
            files: vec![RestrictedFile {
                domain: DOMAIN.to_owned(),
                path: "Private/Pay.md".to_owned(),
                ..RestrictedFile::default()
            }],
            ..RestrictedFiles::default()
        });
        let chat = |left_out: &str| {
            let input = CreateChatInput {
                title: "Commands".to_owned(),
                retention: None,
                retention_days: None,
            };
            let id = engine.create_chat(input).unwrap().value.id;
            for number in 0..5 {
                engine
                    .append_chat_tool_result(AppendChatToolResultInput {
                        chat_id: id.clone(),
                        run_id: "run_commands".to_owned(),
                        tool_call_id: format!("call_{number}"),
                        tool_name: "bash".to_owned(),
                        content: format!(
                            r#"{{"output":"x","path":"Open.md","left_out":[{left_out}]}}"#
                        ),
                        epoch: None,
                        expected_chat_revision: engine.read_chat(&id).unwrap().chat.revision,
                    })
                    .unwrap();
            }
            id
        };
        let saw = chat("");
        let didnt = chat(&format!("{DOMAIN:?}"));
        let looks = |pass: &dyn Fn()| {
            let before = engine.work_counts();
            pass();
            let counts = engine.work_counts().since(before);
            (counts.restricted_looks, counts.restricted_file_looks)
        };
        for (id, sources) in [(&saw, 1), (&didnt, 0)] {
            let pass = || assert_eq!(engine.sources_of_chat(id).unwrap().len(), sources);
            assert_eq!(looks(&pass), (1, 1));
        }
        let listed: Vec<String> = engine
            .synced_listing()
            .unwrap()
            .files
            .into_iter()
            .map(|file| file.relative_path)
            .collect();
        assert_eq!(
            looks(&|| engine.keep_chats_that_read(&listed).unwrap()),
            (1, 1)
        );
    }

    #[test]
    fn a_result_names_what_it_read() {
        let (_folder, _data, engine) = workspace();
        share(&engine);
        let found =
            serde_json::json!({ "results": [{ "path": "Private/Pay.md", "title": "Pay" }] });
        assert_eq!(engine.sources_in(&found).len(), 1);
        assert_eq!(engine.sources_in_text(None, "Sum up [[Pay]].").len(), 1);
        let result = |content: &str| {
            engine
                .sources_of_message("", &ChatMessageKind::ToolResult, Some("bash"), content)
                .len()
        };
        assert_eq!(result(r#"{"output":"x"}"#), 1);
        assert_eq!(
            result(&format!(r#"{{"output":"x","left_out":["{DOMAIN}"]}}"#)),
            0
        );
    }
}

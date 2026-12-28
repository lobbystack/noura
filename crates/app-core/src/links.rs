//! Where the links and embeds in a note lead. A target resolves the way
//! Obsidian and today's app resolve it: relative to the note, then from the
//! workspace root, then by file name anywhere in the workspace, ignoring
//! case and preferring the note's folder and then the shortest path. `Plan`
//! finds `Plan.md`. Resolution reads the newest listing of the workspace's
//! files, which holds nothing outside the workspace, so a link never leads
//! out of it.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use local_core::WorkspaceEngine;
pub use workspace_format::links::body_links;

use crate::FileTree;
use crate::pdf::{PdfTile, is_pdf, page_in_link};
use crate::pdf_embed::{PdfEmbedArea, PdfEmbedState, PdfEmbedViewer, PdfEmbeds};
use crate::remote_images::{RemoteImageState, RemoteImages};
use crate::watch::Snapshot;

/// How much of an embedded note's text an embed shows, in characters.
pub const EMBED_PREVIEW_CHARS: usize = 800;

/// How much of an embedded note an embed reads, in bytes: enough for
/// frontmatter as long as the editor's 256 KiB lookahead and the text
/// after it.
const EMBED_READ_BYTES: usize = 256 * 1024 + 4 * EMBED_PREVIEW_CHARS;

/// The open workspace's files as its newest listing shows them, and what
/// the notes embedded so far show. The session updates it with each
/// listing, and every note's links read it.
#[derive(Clone, Default)]
pub(crate) struct LinkFiles {
    index: Arc<RwLock<Arc<LinkIndex>>>,
    embeds: Arc<Embeds>,
    pdfs: Arc<PdfEmbeds>,
}

impl LinkFiles {
    /// The index of the files `tree` lists, whose revisions `snapshot`
    /// holds, for [`Self::list`]. It takes no lock, so a caller builds it
    /// before taking its own.
    pub(crate) fn index(tree: &FileTree, snapshot: &Snapshot) -> LinkIndex {
        let mut index = LinkIndex::new(tree.file_paths());
        index.revisions = snapshot
            .entries
            .iter()
            .filter_map(|entry| {
                let revision = entry.revision.clone()?;
                Some((entry.relative_path.clone(), revision))
            })
            .collect();
        index.types = snapshot
            .entries
            .iter()
            .filter_map(|entry| Some((entry.relative_path.clone(), entry.object_type.clone()?)))
            .collect();
        index
    }

    /// Take `index`, which [`Self::index`] built from the newest listing.
    pub(crate) fn list(&self, mut index: LinkIndex) {
        let mut current = self
            .index
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        index.seq = current.seq + 1;
        // A note or PDF that left the workspace takes what its embeds
        // showed with it.
        self.embeds
            .notes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .retain(|(path, _), _| index.paths.contains(path));
        self.embeds
            .headings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .retain(|path, _| index.paths.contains(path));
        self.pdfs.retain(&index.paths);
        *current = Arc::new(index);
    }

    fn get(&self) -> Arc<LinkIndex> {
        self.index
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// The newest listing's index, to look up revisions.
    pub(crate) fn listing(&self) -> Arc<LinkIndex> {
        self.get()
    }
}

/// The workspace's files, by path and by lowercase file name, so a note
/// with many links resolves them quickly in a large workspace.
#[derive(Default)]
pub(crate) struct LinkIndex {
    /// Counts the listings so far.
    seq: u64,
    paths: HashSet<String>,
    /// The files, for the workspace format's link resolution.
    targets: workspace_format::links::LinkTargets,
    /// How many files show each name in the file tree, by lowercase name.
    shown_names: HashMap<String, usize>,
    /// Each indexed file's revision.
    revisions: HashMap<String, String>,
    /// The type of each file that holds an object, such as `task`.
    types: HashMap<String, String>,
}

impl LinkIndex {
    pub(crate) fn new<'a>(files: impl IntoIterator<Item = &'a str>) -> Self {
        let mut index = Self::default();
        for file in files {
            *index.shown_names.entry(shown_lowercase(file)).or_default() += 1;
            index.targets.insert(file);
            index.paths.insert(file.to_owned());
        }
        index
    }

    /// The revision of the file at `path` in this listing, when the index
    /// holds one.
    pub(crate) fn revision(&self, path: &str) -> Option<&str> {
        self.revisions.get(path).map(String::as_str)
    }

    /// Which version of the file at `path` this listing shows: its
    /// revision, or for a file without one, the listing itself.
    fn version(&self, path: &str) -> Version {
        match self.revisions.get(path) {
            Some(revision) => Version::Revision(revision.clone()),
            None => Version::Listing(self.seq),
        }
    }
}

/// A version of a file, as a listing shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Version {
    Revision(String),
    /// A file without a revision counts as changed in every listing.
    Listing(u64),
}

/// What the notes embedded so far show, kept across listings.
#[derive(Default)]
struct Embeds {
    /// What each embed shows, by the note's path and the heading or block
    /// it names, `""` for none.
    notes: Reads<(String, String), Option<NoteEmbed>>,
    /// The text of each heading of the notes `[[Note#` suggests headings
    /// of, in order, by path.
    headings: Reads<String, Arc<Vec<String>>>,
    /// The sections of the embedded notes that link to their own, by path.
    sections: Reads<String, Arc<NoteSections>>,
    /// Every alias the workspace's notes give themselves, with the note's
    /// path, as of the listing they were read for.
    aliases: Reads<(), Arc<Vec<(String, String)>>>,
    /// Counts the reads finished so far.
    read: AtomicU64,
}

/// The headings and blocks of one version of a note's text, which say
/// whether a link with only a `#heading` or `#^id` part leads to one.
#[derive(Debug, Default)]
pub struct NoteSections {
    text: String,
    headings: Vec<workspace_format::links::Heading>,
    /// What [`Self::holds`] answered so far, by target.
    asked: Mutex<HashMap<String, bool>>,
}

impl NoteSections {
    pub fn new(text: String) -> Self {
        Self {
            headings: workspace_format::links::headings(&text),
            text,
            asked: Mutex::default(),
        }
    }

    /// Whether following `target`, which has only a `#heading` or `#^id`
    /// part, shows a part of the note.
    pub fn holds(&self, target: &str) -> bool {
        let mut asked = self
            .asked
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(found) = asked.get(target) {
            return *found;
        }
        let found = link_path(target).is_empty()
            && link_fragment(target).is_some_and(|fragment| {
                workspace_format::links::fragment_range_among(&self.text, &self.headings, fragment)
                    .is_some()
            });
        asked.insert(target.to_owned(), found);
        found
    }
}

/// What the reads on other threads found, by what each read.
type Reads<K, T> = Mutex<HashMap<K, BackgroundRead<T>>>;

/// What a read on another thread found, and which version of the file it
/// read.
struct BackgroundRead<T> {
    /// The version the newest read started on.
    version: Version,
    /// `None` until the first read ends, then what the newest read found.
    shown: Option<T>,
    /// A read runs on another thread.
    reading: bool,
}

/// What the newest read of `key` among `reads` found, or `None` until one
/// ends. Starts `read` on another thread when none ran yet, or when
/// `version` differs from the one the newest read started on, unless a
/// read runs already. When it ends, the read counter of `embeds` goes up
/// and `done` runs.
fn read_in_background<K, T>(
    embeds: &Arc<Embeds>,
    reads: fn(&Embeds) -> &Reads<K, T>,
    key: K,
    version: Version,
    read: impl FnOnce() -> T + Send + 'static,
    done: impl FnOnce() + Send + 'static,
) -> Option<T>
where
    K: Eq + std::hash::Hash + Clone + Send + 'static,
    T: Clone + Send + 'static,
{
    let mut entries = reads(embeds)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let entry = entries
        .entry(key.clone())
        .or_insert_with(|| BackgroundRead {
            version: version.clone(),
            shown: None,
            reading: false,
        });
    let unread = entry.shown.is_none() && !entry.reading;
    if unread || (entry.version != version && !entry.reading) {
        entry.version = version;
        entry.reading = true;
        let embeds = Arc::clone(embeds);
        std::thread::spawn(move || {
            let found = read();
            if let Some(entry) = reads(&embeds)
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .get_mut(&key)
            {
                entry.shown = Some(found);
                entry.reading = false;
            }
            embeds.read.fetch_add(1, Ordering::SeqCst);
            done();
        });
    }
    entry.shown.clone()
}

/// The largest workspace image a note draws, in bytes, as today's app.
pub const MAX_IMAGE_BYTES: i64 = 20 * 1024 * 1024;

/// The image formats a note draws inline, as today's app shows them.
pub const IMAGE_EXTENSIONS: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "avif"];

/// Whether `path` names an image in a format a note draws.
pub fn is_image(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').is_some_and(|(stem, extension)| {
        !stem.is_empty()
            && IMAGE_EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
    })
}

/// A workspace image a note draws: its path, its bytes and their version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteImage {
    pub path: String,
    pub bytes: Vec<u8>,
    pub version: ImageVersion,
}

/// Which file an image link led to and which version of it: its path, its
/// size and its modification time. A note reads an image again only when
/// this changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageVersion {
    path: String,
    len: u64,
    modified: Option<std::time::SystemTime>,
}

/// The path from the folder of the note at `source` to the workspace
/// path `path`, for reads that resolve relative to the note.
fn relative_target(source: &str, path: &str) -> String {
    let from: Vec<&str> = folder_of(source)
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let to: Vec<&str> = path.split('/').collect();
    let mut shared = 0;
    while shared < from.len() && shared + 1 < to.len() && from[shared] == to[shared] {
        shared += 1;
    }
    std::iter::repeat_n("..", from.len() - shared)
        .chain(to[shared..].iter().copied())
        .collect::<Vec<_>>()
        .join("/")
}

/// What an embedded note shows: its title, which is its file name, and
/// the first [`EMBED_PREVIEW_CHARS`] characters of its text, or of the
/// section the embed names, with `…` when more follows. A note of Noura's
/// own shows the text after its frontmatter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteEmbed {
    /// The note's workspace path, which its links lead from.
    pub path: String,
    pub title: String,
    pub text: String,
}

/// Where an embedded note stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteEmbedState {
    /// Its read runs on another thread. The title comes from the file name
    /// and is already known.
    Reading {
        title: String,
    },
    Read(NoteEmbed),
}

/// The title an embed of the note at `path` shows: its file name.
fn embed_title(path: &str) -> String {
    crate::files::shown_name(
        path.rsplit('/').next().unwrap_or(path),
        crate::EntryKind::File,
    )
}

/// Whether `@` in a chat offers the file at `path`: not a chat's, and not
/// the record of a run.
fn offered_in_chats(index: &LinkIndex, path: &str) -> bool {
    let chats = workspace_format::chat_files::CHATS_FOLDER;
    let in_chats = path
        .split_once('/')
        .is_some_and(|(top, _)| top.eq_ignore_ascii_case(chats));
    !in_chats
        && !matches!(
            index.types.get(path).map(String::as_str),
            Some("chat" | "chat-message" | workspace_format::orb::ORB_RUN_TYPE)
        )
}

/// The files of `index` that match `typed` and `keep` lets through, and
/// the notes whose alias among `aliases` does, each with that alias: the
/// best `limit`, best first, in the order [`NoteLinks::suggest`] gives.
fn ranked_files<'a>(
    index: &'a LinkIndex,
    aliases: &'a [(String, String)],
    typed: &str,
    limit: usize,
    keep: impl Fn(&str) -> bool,
) -> Vec<(&'a str, Option<&'a str>)> {
    // What each suggestion ranks by, best first, then whether it's an
    // alias, so a file comes before an alias that ranks the same.
    let mut ranked: Vec<(Rank, &str, &str, Option<&str>)> = Vec::new();
    match crate::quick_open::NameScorer::new(typed) {
        None => {
            for path in index.paths.iter().filter(|path| keep(path)) {
                let file_name = path.rsplit('/').next().unwrap_or(path);
                let name = crate::files::sort_key(crate::files::without_md(file_name));
                ranked.push((Rank::Name(name), "", path, None));
            }
            for (alias, path) in aliases.iter().filter(|(_, path)| keep(path)) {
                let name = crate::files::sort_key(alias);
                ranked.push((Rank::Name(name), alias, path, Some(alias)));
            }
        }
        Some(mut scorer) => {
            let files = crate::quick_open::scored(
                index
                    .paths
                    .iter()
                    .map(String::as_str)
                    .filter(|path| keep(path)),
                typed,
            );
            for found in files {
                let rank = Rank::Score(Reverse(found.score), found.name.len());
                ranked.push((rank, "", found.path, None));
            }
            for (alias, path) in aliases.iter().filter(|(_, path)| keep(path)) {
                if let Some(score) = scorer.score(alias) {
                    let rank = Rank::Score(Reverse(score), alias.len());
                    ranked.push((rank, alias, path, Some(alias)));
                }
            }
        }
    }
    let order = |left: &(Rank, &str, &str, Option<&str>),
                 right: &(Rank, &str, &str, Option<&str>)| {
        (&left.0, left.3.is_some(), left.2, left.1).cmp(&(
            &right.0,
            right.3.is_some(),
            right.2,
            right.1,
        ))
    };
    // Only the suggestions shown need their order.
    if ranked.len() > limit {
        ranked.select_nth_unstable_by(limit - 1, order);
        ranked.truncate(limit);
    }
    ranked.sort_by(order);
    ranked
        .into_iter()
        .map(|(_, _, path, alias)| (path, alias))
        .collect()
}

/// What a suggestion for `[[` ranks by, the better first.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    /// With nothing typed: the name, folded for sorting.
    Name(String),
    /// How well the name matches what's typed, then its length.
    Score(Reverse<crate::quick_open::MatchScore>, usize),
}

/// How many files typing `[[` suggests at most.
pub const LINK_SUGGESTION_LIMIT: usize = 10;

/// A workspace file, a note's alias or a heading in a note that typing
/// `[[` in a note offers to link to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkSuggestion {
    /// The name the file tree shows, where Markdown files appear without
    /// `.md`; or the alias; or the heading's text.
    pub name: String,
    /// The folder that holds the file, `""` at the top of the workspace,
    /// when another file shows the same name.
    pub folder: Option<String>,
    /// What picking it puts between `[[` and `]]`: the file's name, or for
    /// a name another file shares, its path, neither with `.md`. An alias
    /// adds `|` and the alias, and a heading `#` and the heading.
    pub link: String,
    /// For an alias, the name the file tree shows for its note.
    pub alias_of: Option<String>,
}

/// How many files typing `@` in a chat offers at most.
pub const CHAT_MENTION_LIMIT: usize = 20;

/// A workspace file that typing `@` in a chat offers to mention.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMention {
    /// The name the file tree shows, or the alias that matched.
    pub title: String,
    /// The folder that holds the file, `""` at the top of the workspace.
    pub folder: String,
    /// The object's type, such as `note`, `task` or `project`, or none for
    /// a file that holds no object.
    pub object_type: Option<String>,
    /// What kind of file it is, for its icon.
    pub kind: crate::FileKind,
    /// Its workspace path.
    pub path: String,
    /// What picking it puts in the message, as `[[Garden]]`.
    pub link: String,
}

/// A file a message of yours names, for drawing the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageFile {
    /// The link in the message's text, `![[` and `]]` included, in bytes.
    pub range: std::ops::Range<usize>,
    /// Whether the message attaches the file, as `![[photo.png]]` does, or
    /// only mentions it.
    pub attached: bool,
    /// The link's label, or the name the file tree shows.
    pub name: String,
    pub kind: crate::FileKind,
    /// Its workspace path, or none when the file is gone.
    pub path: Option<String>,
}

/// The name the file tree shows for the file at `path`, in lowercase.
fn shown_lowercase(path: &str) -> String {
    embed_title(path).to_lowercase()
}

/// What the links in one note lead to. A note's editor holds one and asks
/// it about each link and embed it draws; it reads the workspace's newest
/// listing, so links follow files as they appear, move and go.
#[derive(Clone)]
pub struct NoteLinks {
    source: String,
    files: LinkFiles,
    engine: Arc<WorkspaceEngine>,
    remote: Arc<RemoteImages>,
}

impl NoteLinks {
    pub(crate) fn new(
        source: &str,
        files: LinkFiles,
        engine: Arc<WorkspaceEngine>,
        remote: Arc<RemoteImages>,
    ) -> Self {
        Self {
            source: source.to_owned(),
            files,
            engine,
            remote,
        }
    }

    /// Where the remote image at `url` stands. Asking sends no request.
    pub fn remote_image(&self, url: &str) -> RemoteImageState {
        self.remote.state(url)
    }

    /// Load the remote image at `url`, as Load image asks: once, unless it
    /// failed, when this tries again. `done` runs when the load ends.
    pub fn load_remote_image(&self, url: &str, done: impl FnOnce() + Send + 'static) {
        self.remote.load(url, done);
    }

    /// Changes whenever a remote image's load ends.
    pub fn remote_seq(&self) -> u64 {
        self.remote.seq()
    }

    /// The workspace path of the note these links belong to.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Changes with each listing of the workspace's files, after which any
    /// answer may differ.
    pub fn seq(&self) -> u64 {
        self.files.get().seq
    }

    /// Changes whenever a read on another thread finishes: an embedded
    /// note's, or the headings or aliases [`Self::suggest`] offers.
    pub fn embeds_seq(&self) -> u64 {
        self.files.embeds.read.load(Ordering::SeqCst)
    }

    /// Changes whenever an embedded PDF opens with other pages, locks or
    /// fails, after which what [`Self::pdf_embed`] answers may differ.
    pub fn pdf_embeds_seq(&self) -> u64 {
        self.files.pdfs.seq()
    }

    /// The workspace PDF that `target` leads to, and the page its
    /// `#page=` fragment names: `None` for none, or for one that isn't a
    /// whole number from 1. `None` altogether when `target` names no PDF
    /// in the workspace.
    pub fn pdf_link(&self, target: &str) -> Option<(String, Option<u32>)> {
        let path = self.resolve(target)?;
        is_pdf(&path).then(|| (path, page_in_link(target)))
    }

    /// What an `![[file.pdf#page=2]]` embed shows: the page its fragment
    /// names, page 1 for none or an invalid one, or the last page for one
    /// past the end, with the page's size. `None` when `target` names no
    /// PDF in the workspace. The first ask starts reading the PDF on a
    /// thread of its own and answers [`Opening`](PdfEmbedState::Opening)
    /// until it opens. After a newer listing of the files, the next ask
    /// checks the file, and the thread reads it again if another app
    /// replaced it. Embedding writes nothing.
    pub fn pdf_embed(&self, target: &str) -> Option<PdfEmbedState> {
        let listing = self.files.get().seq;
        let (path, asked) = self.pdf_link(target)?;
        Some(self.files.pdfs.state(&self.engine, &path, asked, listing))
    }

    /// A viewer of the PDF embeds, for one client that draws them, such
    /// as a note's editor in one window. `wake` runs whenever a tile of a
    /// PDF a note embeds arrives.
    pub fn pdf_embed_viewer(&self, wake: impl Fn() + Send + Sync + 'static) -> PdfEmbedViewer {
        self.files.pdfs.viewer(Arc::new(wake))
    }

    /// `viewer` shows `area` of the page the embed of `target` names: the
    /// PDF's thread draws the tiles there, then those near there. Returns
    /// every tile kept of the page, those at `area`'s density last. Empty
    /// until the PDF opens, and when `target` names no PDF.
    pub fn pdf_embed_tiles(
        &self,
        target: &str,
        viewer: &PdfEmbedViewer,
        area: PdfEmbedArea,
    ) -> Vec<PdfTile> {
        let listing = self.files.get().seq;
        let Some((path, asked)) = self.pdf_link(target) else {
            return Vec::new();
        };
        self.files
            .pdfs
            .tiles(&self.engine, &path, asked, listing, viewer, area)
    }

    /// How many bytes of pixels the tiles of every embedded PDF hold.
    #[cfg(feature = "test-hooks")]
    pub fn pdf_embed_tile_bytes_for_testing(&self) -> usize {
        self.files.pdfs.tile_bytes()
    }

    /// How many PDFs that notes embed have a thread running.
    #[cfg(feature = "test-hooks")]
    pub fn pdf_embed_threads_for_testing(&self) -> usize {
        self.files.pdfs.threads()
    }

    /// The workspace file `target` leads to, or `None` when it names no
    /// file in the workspace. A `#heading` part is ignored.
    pub fn resolve(&self, target: &str) -> Option<String> {
        resolve_link_path(&self.source, target, &self.files.get())
    }

    /// Whether following a link to `target` from this note leads
    /// somewhere: to a web page for an `http`, `https` or `www.` address,
    /// as [`App::follow_note_link`](crate::App::follow_note_link) sends
    /// it, or to a workspace file.
    pub fn leads_somewhere(&self, target: &str) -> bool {
        web_address(target.trim()).is_some() || self.resolve(target).is_some()
    }

    /// Whether following a link to `target`, which leads to no file yet,
    /// offers to create the note it names, as
    /// [`App::follow_note_link`](crate::App::follow_note_link) does.
    pub fn can_create(&self, target: &str) -> bool {
        new_note_path(&self.source, target).is_some()
    }

    /// What the links written in the file at `source` lead to, such as one
    /// whose text this note embeds.
    pub fn of(&self, source: &str) -> Self {
        Self {
            source: source.to_owned(),
            ..self.clone()
        }
    }

    /// Whether the file of this note holds what `target`, a link with only
    /// a `#heading` or `#^id` part, names. A read on another thread finds
    /// out: `None` until it ends, and `read` runs when it does.
    pub fn file_holds(&self, target: &str, read: impl FnOnce() + Send + 'static) -> Option<bool> {
        let engine = Arc::clone(&self.engine);
        let path = self.source.clone();
        let sections = read_in_background(
            &self.files.embeds,
            |embeds| &embeds.sections,
            path.clone(),
            self.files.get().version(&path),
            move || {
                let text = engine.read_raw_markdown(&path).map(|read| read.body);
                Arc::new(NoteSections::new(text.unwrap_or_default()))
            },
            read,
        )?;
        Some(sections.holds(target))
    }

    /// What typing `[[typed` suggests, best first, at most
    /// [`LINK_SUGGESTION_LIMIT`]: the workspace files, as quick open ranks
    /// them, names before paths, an exact name before a name that starts
    /// with what you typed, and the aliases notes give themselves in their
    /// `aliases` property, ranked by the alias as a name. Nothing typed
    /// lists both by name. Picking an alias puts the note's link, `|` and
    /// the alias in the link, as `Garden|Backyard`. The aliases come from
    /// a read on another thread once per listing of the files: until the
    /// first ends, they're missing, and `read` runs when it ends.
    ///
    /// After `#`, as in `[[Plan#go`, it suggests the headings of the note
    /// before `#` instead, ranked the same way by their text, or in the
    /// note's order when nothing follows `#`. Picking one puts the note's
    /// link, `#` and the heading in the link. `[[#` suggests the headings
    /// of `text`, the text of this note as its editor shows it, and so
    /// does a link to this note. Another note's headings come from a read
    /// on another thread: until it ends, they're missing, and `read` runs
    /// when it ends. Suggesting writes nothing.
    pub fn suggest(
        &self,
        typed: &str,
        text: &str,
        read: impl FnOnce() + Send + 'static,
    ) -> Vec<LinkSuggestion> {
        let index = self.files.get();
        if let Some((note, heading)) = typed.split_once('#') {
            return self.suggest_headings(&index, note, heading, text, read);
        }
        let aliases = self.aliases(&index, read);
        let ranked = ranked_files(&index, &aliases, typed, LINK_SUGGESTION_LIMIT, |_| true);
        ranked
            .into_iter()
            .map(|(path, alias)| {
                let file = self.suggestion(&index, path);
                match alias {
                    None => file,
                    Some(alias) => LinkSuggestion {
                        link: format!("{}|{alias}", file.link),
                        name: alias.to_owned(),
                        folder: file.folder,
                        alias_of: Some(file.name),
                    },
                }
            })
            .collect()
    }

    /// The workspace files that `@` followed by `typed` offers in a chat:
    /// the best [`CHAT_MENTION_LIMIT`], ranked as [`Self::suggest`] ranks
    /// them, by name, alias and path. Chats, what they hold and run
    /// records are left out. `read` runs as it does there.
    pub(crate) fn mentions(
        &self,
        typed: &str,
        allow: impl Fn(&str) -> bool,
        read: impl FnOnce() + Send + 'static,
    ) -> Vec<ChatMention> {
        let index = self.files.get();
        let aliases = self.aliases(&index, read);
        let keep = |path: &str| offered_in_chats(&index, path) && allow(path);
        ranked_files(&index, &aliases, typed, CHAT_MENTION_LIMIT, keep)
            .into_iter()
            .map(|(path, alias)| self.mention(&index, path, alias))
            .collect()
    }

    /// `paths` as [`Self::mentions`] offers them, in their order.
    pub(crate) fn mentions_of<'a>(
        &self,
        paths: impl IntoIterator<Item = &'a str>,
    ) -> Vec<ChatMention> {
        let index = self.files.get();
        paths
            .into_iter()
            .filter(|path| index.paths.contains(*path) && offered_in_chats(&index, path))
            .take(CHAT_MENTION_LIMIT)
            .map(|path| self.mention(&index, path, None))
            .collect()
    }

    fn mention(&self, index: &LinkIndex, path: &str, alias: Option<&str>) -> ChatMention {
        let file = self.suggestion(index, path);
        // The link stays the file's own: its title then follows a rename.
        ChatMention {
            title: alias.map_or(file.name, str::to_owned),
            folder: folder_of(path).to_owned(),
            object_type: index.types.get(path).cloned(),
            kind: crate::FileKind::from_path(path),
            path: path.to_owned(),
            link: format!("[[{}]]", file.link),
        }
    }

    /// The files the links in `text`, a message of yours, lead to, in the
    /// order they stand.
    pub(crate) fn message_files(&self, text: &str) -> Vec<MessageFile> {
        let index = self.files.get();
        workspace_format::links::body_links(text)
            .into_iter()
            .map(|link| {
                let target = &text[link.target];
                let path = resolve_link_path(&self.source, target, &index);
                let named = path.clone().unwrap_or_else(|| link_path(target));
                MessageFile {
                    range: link.whole,
                    attached: link.embed,
                    name: link
                        .label
                        .map_or_else(|| embed_title(&named), |label| text[label].to_owned()),
                    kind: crate::FileKind::from_path(&named),
                    path,
                }
            })
            .collect()
    }

    /// The aliases the workspace's notes give themselves, with each note's
    /// path, as [`Self::suggest`] offers them: none that names the note
    /// itself, or that would break a link as its label. Read on another
    /// thread once per listing; `read` runs when a read ends.
    fn aliases(
        &self,
        index: &LinkIndex,
        read: impl FnOnce() + Send + 'static,
    ) -> Vec<(String, String)> {
        let engine = Arc::clone(&self.engine);
        let found = read_in_background(
            &self.files.embeds,
            |embeds| &embeds.aliases,
            (),
            Version::Listing(index.seq),
            move || Arc::new(engine.link_aliases().unwrap_or_default()),
            read,
        )
        .unwrap_or_default();
        found
            .iter()
            .filter(|(alias, path)| {
                index.paths.contains(path)
                    && !alias.contains(['[', ']', '|', '\n', '\r'])
                    && alias.to_lowercase() != embed_title(path).to_lowercase()
            })
            .cloned()
            .collect()
    }

    /// The headings `[[note#typed` suggests, as [`Self::suggest`] says.
    fn suggest_headings(
        &self,
        index: &LinkIndex,
        note: &str,
        typed: &str,
        text: &str,
        read: impl FnOnce() + Send + 'static,
    ) -> Vec<LinkSuggestion> {
        let (link, headings) = if note.trim().is_empty() {
            (String::new(), Arc::new(heading_texts(text)))
        } else {
            let Some(path) = resolve_link_path(&self.source, note, index) else {
                return Vec::new();
            };
            if !crate::files::is_markdown(&path) {
                return Vec::new();
            }
            let headings = if path == self.source {
                Arc::new(heading_texts(text))
            } else {
                let engine = Arc::clone(&self.engine);
                let reading = path.clone();
                read_in_background(
                    &self.files.embeds,
                    |embeds| &embeds.headings,
                    path.clone(),
                    index.version(&path),
                    move || {
                        let text = engine.read_raw_markdown(&reading).map(|read| read.body);
                        Arc::new(text.map(|text| heading_texts(&text)).unwrap_or_default())
                    },
                    read,
                )
                .unwrap_or_default()
            };
            (self.suggestion(index, &path).link, headings)
        };
        // Two headings with one text lead to the first: offer it once.
        let mut seen = HashSet::new();
        let unique = headings
            .iter()
            .filter(|heading| seen.insert(heading.to_lowercase()));
        let ranked: Vec<&String> = match crate::quick_open::NameScorer::new(typed) {
            None => unique.collect(),
            Some(mut scorer) => {
                let mut scored: Vec<_> = unique
                    .enumerate()
                    .filter_map(|(at, heading)| Some((scorer.score(heading)?, at, heading)))
                    .collect();
                scored.sort_by(
                    |(left, left_at, left_text), (right, right_at, right_text)| {
                        right
                            .cmp(left)
                            .then(left_text.len().cmp(&right_text.len()))
                            .then(left_at.cmp(right_at))
                    },
                );
                scored.into_iter().map(|(_, _, heading)| heading).collect()
            }
        };
        ranked
            .into_iter()
            .take(LINK_SUGGESTION_LIMIT)
            .map(|heading| LinkSuggestion {
                name: heading.clone(),
                folder: None,
                link: format!("{link}#{}", heading_in_link(heading)),
                alias_of: None,
            })
            .collect()
    }

    /// How `[[` offers the file at `path`. A unique name links by name and
    /// a shared one by path. When that leads to another file from this
    /// note, the link is the path from the top of the workspace, then the
    /// path with `.md`, as for `Report.pdf.md` beside `Report.pdf`.
    fn suggestion(&self, index: &LinkIndex, path: &str) -> LinkSuggestion {
        let name = embed_title(path);
        let shared = index
            .shown_names
            .get(&name.to_lowercase())
            .is_some_and(|count| *count > 1);
        let without_md = if crate::files::is_markdown(path) {
            &path[..path.len() - 3]
        } else {
            path
        };
        let mut links = vec![
            without_md.to_owned(),
            format!("/{without_md}"),
            path.to_owned(),
            format!("/{path}"),
        ];
        if !shared {
            links.insert(0, name.clone());
        }
        let leads_here =
            |link: &String| resolve_link_path(&self.source, link, index).as_deref() == Some(path);
        // A file no link reaches, as `Plan` beside `Plan.md`, keeps the
        // first.
        let link = links
            .iter()
            .find(|link| leads_here(link))
            .unwrap_or(&links[0])
            .clone();
        LinkSuggestion {
            folder: shared.then(|| folder_of(path).to_owned()),
            name,
            link,
            alias_of: None,
        }
    }

    /// What an `![[target]]` embed shows when `target` names a Markdown
    /// note, or `None` when it names anything else or nothing, or the note
    /// can't be read. A `#heading` or `#^block` part shows that section,
    /// as [`workspace_format::links::section_range`] finds it, and the
    /// note's start when the note holds no such section. The first ask
    /// starts a read of the note on another thread and answers
    /// [`Reading`](NoteEmbedState::Reading) until it ends; `read` runs
    /// when that read ends. Once the note's revision changes in a newer
    /// listing, the next ask reads it again and answers what the last read
    /// found until the new one ends. Embedding writes nothing.
    pub fn embed(
        &self,
        target: &str,
        read: impl FnOnce() + Send + 'static,
    ) -> Option<NoteEmbedState> {
        let index = self.files.get();
        let path = resolve_link_path(&self.source, target, &index)?;
        if !crate::files::is_markdown(&path) {
            return None;
        }
        let fragment = link_fragment(target).unwrap_or_default().to_owned();
        let links = self.clone();
        let key = (path.clone(), fragment.clone());
        let shown = read_in_background(
            &self.files.embeds,
            |embeds| &embeds.notes,
            key,
            index.version(&path),
            {
                let path = path.clone();
                move || links.read_embed(&path, &fragment)
            },
            read,
        );
        match shown {
            Some(shown) => shown.map(NoteEmbedState::Read),
            None => Some(NoteEmbedState::Reading {
                title: embed_title(&path),
            }),
        }
    }

    /// Which version of the workspace image `target` names is on disk,
    /// without reading it: `None` when it names no image in a format Noura
    /// shows, or one Noura may not read, such as a file behind a symlink.
    pub fn image_version(&self, target: &str) -> Option<ImageVersion> {
        let path = self.resolve(target)?;
        if !is_image(&path) {
            return None;
        }
        let relative = relative_target(&self.source, &path);
        let (found, len, modified) = self
            .engine
            .local_asset_version(&self.source, &relative)
            .ok()?;
        (found == path).then_some(ImageVersion {
            path,
            len,
            modified,
        })
    }

    /// The workspace image `target` names, read through the workspace's
    /// containment checks: `None` when it names no image in a format
    /// Noura shows, sits behind a symlink, can't be read or is larger than
    /// [`MAX_IMAGE_BYTES`].
    pub fn image(&self, target: &str) -> Option<NoteImage> {
        // The version comes first, so a write during the read makes the
        // next version differ and the note read the image again.
        let version = self.image_version(target)?;
        let relative = relative_target(&self.source, &version.path);
        let (read, bytes) = self
            .engine
            .read_local_asset(&self.source, &relative, MAX_IMAGE_BYTES)
            .ok()?;
        (read == version.path).then_some(NoteImage {
            path: read,
            bytes,
            version,
        })
    }

    /// What an embed of the note at `path` shows: the section `fragment`
    /// names, or the note's start for none or one the note doesn't hold.
    /// A section can be anywhere in the note, so naming one reads it whole.
    fn read_embed(&self, path: &str, fragment: &str) -> Option<NoteEmbed> {
        let body = if fragment.is_empty() {
            self.engine
                .read_raw_markdown_start(path, EMBED_READ_BYTES)
                .ok()?
        } else {
            self.engine.read_raw_markdown(path).ok()?.body
        };
        let section = Some(fragment)
            .filter(|fragment| !fragment.is_empty())
            .and_then(|fragment| workspace_format::links::section_range(&body, fragment));
        let text = match section {
            Some(section) => &body[section],
            None => match local_core::parse_markdown(path, body.as_bytes()) {
                local_core::ParsedMarkdown::Managed(_) => {
                    let start = local_core::frontmatter_end(&body).unwrap_or(0);
                    &body[start..]
                }
                _ => body.as_str(),
            },
        };
        Some(NoteEmbed {
            path: path.to_owned(),
            title: embed_title(path),
            text: embed_text(text),
        })
    }
}

/// The first [`EMBED_PREVIEW_CHARS`] characters of `text`, with `…` when
/// more follows. A cut between two lines leaves it on a line of its own, so
/// it can't change what the last one is, such as the end of a code block.
fn embed_text(text: &str) -> String {
    let end = text
        .char_indices()
        .nth(EMBED_PREVIEW_CHARS)
        .map_or(text.len(), |(end, _)| end);
    let (shown, rest) = text.split_at(end);
    if rest.trim().is_empty() {
        return shown.to_owned();
    }
    let trimmed = shown.trim_end();
    let between_lines = shown[trimmed.len()..].contains('\n') || rest.starts_with(['\r', '\n']);
    let gap = if between_lines { "\n\n" } else { "" };
    format!("{trimmed}{gap}\u{2026}")
}

/// `target` without its `#heading` or `#^block` part, percent-decoded as
/// Markdown links write spaces. A target that doesn't decode stays as
/// written.
pub(crate) fn link_path(target: &str) -> String {
    let raw = target.split('#').next().unwrap_or_default().trim();
    percent_decode(raw).unwrap_or_else(|| raw.to_owned())
}

/// The text of each heading in a Markdown file's whole `text`, in order.
fn heading_texts(text: &str) -> Vec<String> {
    workspace_format::links::headings(text)
        .into_iter()
        .map(|heading| heading.text)
        .filter(|text| !text.is_empty())
        .collect()
}

/// `heading` as a link names it after `#`: with each `#`, `^`, `|`, `[`
/// and `]`, which would end or break the link, as a space, and one space
/// between words. The link still finds the heading, as the workspace
/// format lets a space stand for those characters.
fn heading_in_link(heading: &str) -> String {
    heading
        .replace(['#', '^', '|', '[', ']'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The heading or block that `target` names after its path, without a
/// `|label`: `Beds` in `Garden#Beds`, `Spring#Tasks` in
/// `Garden#Spring#Tasks`, and `^tip` in `Garden#^tip` and `Garden^tip`.
/// `None` when it names neither.
pub(crate) fn link_fragment(target: &str) -> Option<&str> {
    let target = target.split('|').next().unwrap_or_default();
    let at = target.find(['#', '^'])?;
    let fragment = match target.as_bytes()[at] {
        b'#' => &target[at + 1..],
        _ => &target[at..],
    }
    .trim();
    (!fragment.is_empty()).then_some(fragment)
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = text.get(index + 1..index + 3)?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

fn folder_of(path: &str) -> &str {
    path.rfind('/').map_or("", |cut| &path[..cut])
}

/// Where Noura creates the note a link to `target`, written in the note
/// at `source`, names when it leads nowhere: a bare title in `source`'s
/// folder, and a path with folders, or one that starts with `/`, from the
/// top of the workspace, as Noura writes path links. A `#heading`, a
/// `|label` and a `^block` part don't count. `None` when the link names
/// no Markdown note: another extension, a scheme, a name the file tree
/// refuses, or a path that leaves the workspace or enters a folder Noura
/// keeps for itself.
pub(crate) fn new_note_path(source: &str, target: &str) -> Option<String> {
    let path = workspace_format::links::link_path(target);
    if is_external_link(&path) {
        return None;
    }
    let (from_top, path) = match path.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, path.as_str()),
    };
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    let title = match name.strip_suffix(".md") {
        Some(title) => title,
        None if has_extension(name) => return None,
        None => name,
    };
    crate::operations::name_problem(title).ok()?;
    if !folders.is_empty() {
        for folder in folders.split('/') {
            crate::operations::name_problem(folder).ok()?;
        }
    }
    let folder = if from_top || !folders.is_empty() {
        folders
    } else {
        folder_of(source)
    };
    let relative = crate::operations::join(folder, &format!("{title}.md"));
    workspace_format::validate_managed_object_path(&relative).ok()?;
    Some(relative)
}

/// Whether the file name `name` ends in an extension, up to 8 letters and
/// digits after its last dot, as links read one: `Report.pdf` has one,
/// `v1.2 notes` doesn't.
fn has_extension(name: &str) -> bool {
    name.rfind('.').is_some_and(|dot| {
        let extension = &name[dot + 1..];
        (1..=8).contains(&extension.len()) && extension.chars().all(|ch| ch.is_ascii_alphanumeric())
    })
}

fn has_scheme(path: &str) -> bool {
    let Some(colon) = path.find(':') else {
        return false;
    };
    let scheme = &path[..colon];
    scheme
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '.' | '-'))
}

/// Whether a link to `url` leads out of the workspace: a web address such
/// as `www.example.com`, or any address with a scheme, as `https:` or
/// `mailto:` have. A one-letter scheme is a Windows drive, as in `C:`.
pub fn is_external_link(url: &str) -> bool {
    let url = url.trim_start();
    url.get(..4)
        .is_some_and(|start| start.eq_ignore_ascii_case("www."))
        || (has_scheme(url) && url.find(':').is_some_and(|colon| colon > 1))
}

/// The web page a link to `target` opens: `target` itself when it starts
/// with `http://` or `https://`, and `https://` before it when it starts
/// with `www.`.
pub(crate) fn web_address(target: &str) -> Option<String> {
    let starts_with = |prefix: &str| {
        target
            .get(..prefix.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
    };
    if starts_with("http://") || starts_with("https://") {
        Some(target.to_owned())
    } else if starts_with("www.") {
        Some(format!("https://{target}"))
    } else {
        None
    }
}

/// Whether `url` names a remote image, which loads only when you ask.
pub fn is_remote_image(url: &str) -> bool {
    let url = url.trim_start();
    ["http://", "https://"].iter().any(|scheme| {
        url.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })
}

/// The file in `files` that `target`, written in the note at `source`,
/// leads to.
pub(crate) fn resolve_link_path(source: &str, target: &str, files: &LinkIndex) -> Option<String> {
    files.targets.resolve(source, target)
}

#[cfg(test)]
mod tests {
    use super::{
        LinkIndex, is_external_link, is_remote_image, link_fragment, link_path, offered_in_chats,
        ranked_files,
    };

    /// A debug build ranks 10,000 files after `@` in about 100 ms: the
    /// bound leaves room for a busy machine.
    #[test]
    fn mentions_stay_quick_with_ten_thousand_files() {
        let paths: Vec<String> = (0..10_000)
            .map(|at| format!("Area {}/Garden note {at}.md", at % 100))
            .chain(["Chats/garden--abc123/files/Garden.md".to_owned()])
            .collect();
        let index = LinkIndex::new(paths.iter().map(String::as_str));
        let keep = |path: &str| offered_in_chats(&index, path);
        let started = std::time::Instant::now();
        for typed in ["g", "garden", "note 9999", "area 7", "zzz"] {
            let found = ranked_files(&index, &[], typed, 20, keep);
            assert!(found.len() <= 20);
            assert!(found.iter().all(|(path, _)| !path.starts_with("Chats/")));
        }
        assert_eq!(
            ranked_files(&index, &[], "note 9999", 20, keep)[0].0,
            "Area 99/Garden note 9999.md"
        );
        let took = started.elapsed();
        println!("six searches took {took:?}");
        assert!(took < std::time::Duration::from_secs(3), "{took:?}");
    }

    #[test]
    fn a_fragment_is_the_heading_or_block_after_the_path() {
        for (target, fragment) in [
            ("Garden#Beds", Some("Beds")),
            ("Garden#Spring#Tasks", Some("Spring#Tasks")),
            ("Garden#^tip", Some("^tip")),
            ("Garden^tip", Some("^tip")),
            ("#Beds", Some("Beds")),
            ("Garden # Beds |the beds", Some("Beds")),
            ("Garden|a #label", None),
            ("Garden#", None),
            ("Garden", None),
        ] {
            assert_eq!(link_fragment(target), fragment, "{target:?}");
        }
    }

    #[test]
    fn web_addresses_and_other_schemes_lead_out_of_the_workspace() {
        for url in [
            "https://example.com",
            "HTTP://example.com/a.png",
            "mailto:me@example.com",
            "obsidian://open?vault=x",
            "  www.example.com",
            "WWW.example.com/page",
        ] {
            assert!(is_external_link(url), "{url:?}");
        }
        for url in [
            "Plan",
            "notes/Plan.md",
            "C:/Users/me/Plan.md",
            "../a b.md",
            ":x",
        ] {
            assert!(!is_external_link(url), "{url:?}");
        }
    }

    #[test]
    fn only_http_and_https_images_are_remote() {
        assert!(is_remote_image("https://example.com/a.png"));
        assert!(is_remote_image(" HTTP://example.com/a.png"));
        assert!(!is_remote_image("pics/a.png"));
        assert!(!is_remote_image("ftp://example.com/a.png"));
        assert!(!is_remote_image("www.example.com/a.png"));
    }

    #[test]
    fn paths_leave_headings_and_decode_spaces() {
        assert_eq!(link_path("Old%20notes.md#Top"), "Old notes.md");
        assert_eq!(link_path("100%"), "100%");
        assert_eq!(link_path("  Plan  "), "Plan");
    }
}

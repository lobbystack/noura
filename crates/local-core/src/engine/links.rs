//! Links by title, kept current (ADR 0005). After a file moves or gets a
//! new title, in Noura or in another app, the engine rewrites every link
//! that led to it, in bodies and in properties, so each still leads
//! there. It reads each file it rewrites and writes only if the file
//! still holds what it read, so an edit that lands meanwhile wins and the
//! file shows up among the workspace's problems instead.
//!
//! Links are looked up among the workspace's Markdown files, which the
//! index lists: a move of another kind of file, such as a PDF, rewrites
//! nothing.
//!
//! Backlinks, outgoing links and unlinked mentions start from the index
//! and then read each file, so what they report holds the file on disk,
//! at the revision they report. Their ranges are byte ranges of the
//! file's text as [`WorkspaceEngine::read_raw_markdown`] gives it:
//! frontmatter included, without a byte-order mark, and with LF for each
//! CRLF. The editor works in that text, so a range stays put in a CRLF
//! file.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

use workspace_format::links::{
    LinkTargets, aliases, body_links, link, link_path, link_title, mention_ranges, names_of,
    property_link, rewrite_body_links, rewrite_links_at, rewrite_property_links,
};

use super::*;

/// How many files with unlinked mentions
/// [`WorkspaceEngine::unlinked_mentions`] reports at most.
pub const MAX_UNLINKED_MENTION_SOURCES: usize = 200;

/// How many files [`WorkspaceEngine::unlinked_mentions`] reads at most to
/// find them: search finds the files that hold a name's words, and some
/// hold them only inside links or code.
const MAX_MENTION_READS: usize = 1000;

/// The largest Markdown file link reads read, in bytes. Backlinks and
/// unlinked mentions leave a larger file out, so every range they report
/// fits in 32 bits.
pub const MAX_LINK_READ_BYTES: u64 = 16 * 1024 * 1024;

/// Where a link stands in a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "name", rename_all = "camelCase")]
pub enum LinkPlace {
    /// The body, after the frontmatter.
    Body,
    /// The property with this name, which holds the link alone or in a
    /// list.
    Property(String),
}

/// A link in a file that leads to the file whose backlinks you asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkMention {
    pub place: LinkPlace,
    /// The whole link, from `[[`, or from the `!` of an embed, through
    /// `]]`, as a byte range of the linking file's text as
    /// [`WorkspaceEngine::read_raw_markdown`] gives its `body`: frontmatter
    /// included, without a byte-order mark, LF for each CRLF. `None` for a
    /// link in a property.
    pub range: Option<Range<usize>>,
}

/// A Markdown file that links to another file, as it is on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Backlink {
    /// The linking file's path.
    pub source: String,
    /// The revision of the file's bytes, whose text the ranges index.
    pub revision: String,
    /// Its links to the file, body links in order and then property
    /// links by property name.
    pub mentions: Vec<LinkMention>,
}

/// A link a Markdown file holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutgoingLink {
    /// The target as written, between `[[` and the `#`, `^`, `|` or `]]`
    /// after it.
    pub target: String,
    /// The heading or block after the target, as
    /// [`workspace_format::links::BodyLink::fragment`] describes it.
    pub fragment: Option<String>,
    /// The path of the file the link leads to, or `None` when no file
    /// matches.
    pub resolved: Option<String>,
    /// Whether the link is an embed, `![[…]]`.
    pub embed: bool,
    pub place: LinkPlace,
    /// The whole link as a byte range of the file's text as
    /// [`WorkspaceEngine::read_raw_markdown`] gives its `body`, as in
    /// [`LinkMention`]. `None` for a link in a property.
    pub range: Option<Range<usize>>,
}

/// Text in a Markdown file that names another file without linking it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnlinkedMention {
    /// The path of the file that holds the text.
    pub source: String,
    /// The revision of the file's bytes, whose text the range indexes.
    pub revision: String,
    /// The text as a byte range of the file's text as
    /// [`WorkspaceEngine::read_raw_markdown`] gives its `body`:
    /// frontmatter included, without a byte-order mark, LF for each CRLF.
    pub range: Range<usize>,
    /// The text as written.
    pub text: String,
}

/// The unlinked mentions of a file, as
/// [`WorkspaceEngine::unlinked_mentions`] finds them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnlinkedMentions {
    /// The mentions, each file's together, files in path order.
    pub mentions: Vec<UnlinkedMention>,
    /// Whether the search read every file that could hold a mention.
    /// `false` when it stopped at the most files it reads or reports, so
    /// other files may hold mentions too.
    pub complete: bool,
}

/// A Markdown file's text as a link read found it.
struct LinkFile {
    /// The revision of the file's bytes.
    revision: String,
    /// The file's text as [`WorkspaceEngine::read_raw_markdown`] gives
    /// it: without a byte-order mark, with LF for each CRLF.
    text: String,
    /// The file's bytes as they are on disk.
    bytes: Vec<u8>,
}

impl LinkFile {
    /// The file that holds `bytes`, or `None` when they aren't UTF-8.
    fn new(bytes: Vec<u8>) -> Option<Self> {
        let (text, _) = workspace_format::raw_text::split_raw_bytes(&bytes).ok()?;
        Some(Self {
            revision: markdown::revision(&bytes),
            text,
            bytes,
        })
    }
}

/// A Markdown file as a link read finds it.
enum LinkRead {
    File(LinkFile),
    /// Larger than [`MAX_LINK_READ_BYTES`].
    TooLarge,
    /// Not UTF-8.
    NotText,
}

/// Test hook: runs with each file's path before a link rewrite writes it.
#[cfg(any(test, feature = "test-hooks"))]
pub type LinkRewriteHook = Box<dyn Fn(&str) + Send + Sync>;

/// A file whose links to a moved file Noura couldn't update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StaleLink {
    /// The link target the file still holds.
    pub target: String,
    /// Where the file it led to went.
    pub moved_to: String,
}

impl WorkspaceEngine {
    /// `path` in canonical sync terms. A local alias becomes its canonical
    /// path; a canonical path already is one. Identity on POSIX.
    pub(super) fn canonical_link_path(&self, path: &str) -> String {
        if self.windows_sync_names() {
            self.sync_canonical_path(path)
                .unwrap_or_else(|| path.to_owned())
        } else {
            path.to_owned()
        }
    }

    /// A canonical file path in local terms, for the paths this module
    /// returns to its callers. Identity on POSIX.
    pub(super) fn local_link_path(&self, path: &str) -> String {
        if path.is_empty() {
            return String::new();
        }
        self.sync_local_path(path)
    }

    /// A link target as canonical text, accepting either the canonical
    /// spelling or a Windows local alias. Identity on POSIX.
    pub(super) fn canonical_link_target(&self, target: &str) -> String {
        if self.windows_sync_names() {
            self.sync_canonical_path(target)
                .unwrap_or_else(|| target.to_owned())
        } else {
            target.to_owned()
        }
    }

    /// The workspace's Markdown files, ready to resolve links against.
    /// They're listed again only after the index changed.
    pub fn link_targets(&self) -> Result<Arc<LinkTargets>> {
        self.targets(&self.link_targets, IndexStore::markdown_paths)
    }

    /// Every file the index lists, of any kind, ready to resolve links
    /// against, as [`link_targets`](Self::link_targets) keeps the Markdown
    /// files.
    pub(super) fn file_targets(&self) -> Result<Arc<LinkTargets>> {
        self.targets(&self.file_targets, IndexStore::file_paths)
    }

    /// The files `list` names, kept in `cache` until the index changes.
    fn targets(
        &self,
        cache: &Mutex<Option<(IndexStamp, Arc<LinkTargets>)>>,
        list: impl Fn(&IndexStore) -> Result<Vec<String>>,
    ) -> Result<Arc<LinkTargets>> {
        self.reconcile_if_needed()?;
        let index = self.index.lock().map_err(|_| lock_error("links_read"))?;
        let stamp = index.change_stamp()?;
        let mut cached = cache.lock().unwrap_or_else(|error| error.into_inner());
        if let Some((cached_stamp, targets)) = cached.as_ref()
            && *cached_stamp == stamp
        {
            return Ok(targets.clone());
        }
        let paths = list(&index)?;
        drop(index);
        let canonical: Vec<String> = paths
            .iter()
            .map(|path| self.canonical_link_path(path))
            .collect();
        let targets = Arc::new(LinkTargets::new(canonical.iter().map(String::as_str)));
        *cached = Some((stamp, targets.clone()));
        Ok(targets)
    }

    /// The file that `link`, written in the file at `source` or at the top
    /// of the workspace when `source` is `None`, leads to. `link` may be
    /// written with its brackets, `[[Garden]]`, or without, `Garden`.
    pub fn resolve_link(&self, source: Option<&str>, link: &str) -> Result<Option<String>> {
        let target = workspace_format::links::property_link(link).unwrap_or(link);
        let target = self.canonical_link_target(target);
        let source = self.canonical_link_path(source.unwrap_or(""));
        Ok(self
            .link_targets()?
            .resolve(&source, &target)
            .map(|found| self.local_link_path(&found)))
    }

    /// The file of any kind that `target`, written in the file at `source`,
    /// leads to: as [`resolve_link`](Self::resolve_link) finds it, but
    /// among every file the index lists, so `photo.jpg` finds the photo
    /// wherever it is, as the editor does.
    pub fn resolve_file(&self, source: Option<&str>, target: &str) -> Result<Option<String>> {
        let target = workspace_format::links::property_link(target).unwrap_or(target);
        let canonical = self.canonical_link_target(target);
        let from = self.canonical_link_path(source.unwrap_or(""));
        Ok(self
            .file_targets()?
            .resolve(&from, &canonical)
            .map(|found| self.local_link_path(&found))
            .or_else(|| self.attachment_at(source.unwrap_or(""), target)))
    }

    /// The link Noura writes for the file at `path` from the file at
    /// `source`, or from the top of the workspace: `[[Title]]`, or
    /// `[[Folder/Title]]` when another file shares the title.
    pub fn link_to_path(&self, source: Option<&str>, path: &str) -> Result<String> {
        let source = self.canonical_link_path(source.unwrap_or(""));
        let path = self.canonical_link_path(path);
        Ok(link(&self.link_targets()?.link_for(&source, &path)))
    }

    /// The link Noura writes for the object with the stable ID `id`.
    pub fn link_to_object(&self, id: &str) -> Result<String> {
        self.reconcile_if_needed()?;
        let location = self
            .index
            .lock()
            .map_err(|_| lock_error("links_read"))?
            .object_location(id)?;
        let path = match location {
            Some((path, _)) => path,
            // Reading the object walks the workspace once before it gives up.
            None => self.read_object(id)?.relative_path,
        };
        self.link_to_path(None, &path)
    }

    /// The Markdown files with a link that leads to the file at `path`, in
    /// path order. The index finds them, so a rebuilt index finds the same.
    pub fn backlinks(&self, path: &str) -> Result<Vec<String>> {
        let targets = self.link_targets()?;
        let wanted = self.canonical_link_path(path);
        let (sources, typed) = {
            let index = self.index.lock().map_err(|_| lock_error("links_read"))?;
            let typed = self.typed_targets(&index)?;
            let mut sources = Vec::new();
            for (source, _, links) in index.link_sources(&names_of(&wanted))? {
                let source_type = index.object_type_at(&source)?;
                sources.push((source, source_type, links));
            }
            (sources, typed)
        };
        Ok(sources
            .into_iter()
            .filter(|(source, source_type, links)| {
                source != path && {
                    let source_canonical = self.canonical_link_path(source);
                    if typed.has(source_type.as_deref()) {
                        // The index doesn't say which property holds a link.
                        return self
                            .read_link_file(source, "links_read")
                            .is_some_and(|file| {
                                let (_, links) = file_links(source, &file);
                                links.iter().any(|link| {
                                    let target = self.canonical_link_target(&link.target);
                                    typed
                                        .resolve(
                                            &targets,
                                            &source_canonical,
                                            source_type.as_deref(),
                                            &link.place,
                                            &target,
                                        )
                                        .as_deref()
                                        == Some(wanted.as_str())
                                })
                            });
                    }
                    links.iter().any(|target| {
                        let target = self.canonical_link_target(target);
                        targets.resolve(&source_canonical, &target).as_deref()
                            == Some(wanted.as_str())
                    })
                }
            })
            .map(|(source, ..)| source)
            .collect())
    }

    /// The Markdown files that link to the file at `path`, as
    /// [`backlinks`](Self::backlinks) finds them, each with the links it
    /// holds now, leaving out the files in the Chats folder. The engine
    /// reads each file and keeps the links that lead to `path` from it, in
    /// its body and its properties. Links in code and a file's links to
    /// itself don't count. A file the engine can't read, such as one only
    /// the cloud holds, is left out. `path`
    /// may name a file of any kind, such as a PDF; the index lists only
    /// Markdown files, so a link that another file of the same name would
    /// take counts for this one.
    pub fn backlink_details(&self, path: &str) -> Result<Vec<Backlink>> {
        const OPERATION: &str = "links_read";
        let targets = self.link_targets_with(path, OPERATION)?;
        let wanted = self.canonical_link_path(path);
        let (sources, typed) = {
            let index = self.index.lock().map_err(|_| lock_error(OPERATION))?;
            (
                index.link_sources(&names_of(&wanted))?,
                self.typed_targets(&index)?,
            )
        };
        let mut found = Vec::new();
        for (source, ..) in sources {
            if source == path || chats::in_chats_folder(&source) {
                continue;
            }
            let Some(file) = self.read_link_file(&source, OPERATION) else {
                continue;
            };
            let source_canonical = self.canonical_link_path(&source);
            let (source_type, links) = file_links(&source, &file);
            let mentions: Vec<LinkMention> = links
                .into_iter()
                .filter(|link| {
                    let target = self.canonical_link_target(&link.target);
                    typed
                        .resolve(
                            &targets,
                            &source_canonical,
                            source_type.as_deref(),
                            &link.place,
                            &target,
                        )
                        .as_deref()
                        == Some(wanted.as_str())
                })
                .map(|link| LinkMention {
                    place: link.place,
                    range: link.range,
                })
                .collect();
            if !mentions.is_empty() {
                found.push(Backlink {
                    source,
                    revision: file.revision,
                    mentions,
                });
            }
        }
        Ok(found)
    }

    /// The links the Markdown file at `path` holds, in its body in order
    /// and then in its properties by property name, each with the file it
    /// leads to. Links in code don't count. A file of another kind holds
    /// none. A link to a file of another kind, such as `[[Report.pdf]]`,
    /// leads to it when it's at that path from the linking file's folder
    /// or from the top of the workspace. Fails with `link_file_too_large`
    /// for a file larger than [`MAX_LINK_READ_BYTES`].
    pub fn outgoing_links(&self, path: &str) -> Result<Vec<OutgoingLink>> {
        const OPERATION: &str = "links_read";
        resolve_for_write(&self.root, path, OPERATION)?;
        if !is_markdown_path(path) {
            return Ok(Vec::new());
        }
        let targets = self.link_targets()?;
        let file = match self.load_link_file(path, OPERATION)? {
            LinkRead::File(file) => file,
            LinkRead::TooLarge => {
                return Err(CoreError::validation(
                    "link_file_too_large",
                    "The file is too large to read its links",
                    OPERATION,
                ));
            }
            LinkRead::NotText => {
                return Err(CoreError::new(
                    "invalid_utf8",
                    ErrorCategory::Parse,
                    "The Markdown file is not UTF-8",
                    OPERATION,
                ));
            }
        };
        let source_canonical = self.canonical_link_path(path);
        let typed = {
            let index = self.index.lock().map_err(|_| lock_error(OPERATION))?;
            self.typed_targets(&index)?
        };
        let (source_type, mut links) = file_links(path, &file);
        for link in &mut links {
            let target = self.canonical_link_target(&link.target);
            link.resolved = typed
                .resolve(
                    &targets,
                    &source_canonical,
                    source_type.as_deref(),
                    &link.place,
                    &target,
                )
                .map(|found| self.local_link_path(&found))
                .or_else(|| self.attachment_at(path, &link.target));
        }
        Ok(links)
    }

    /// Every alias a file's `aliases` property gives it, with the file's
    /// path, in path order: what `[[` can complete besides titles. An
    /// alias doesn't change where a link leads, so a link written for one
    /// is the file's own link with the alias as its label.
    pub fn link_aliases(&self) -> Result<Vec<(String, String)>> {
        self.reconcile_if_needed()?;
        self.index
            .lock()
            .map_err(|_| lock_error("links_read"))?
            .aliases()
    }

    /// The text in other Markdown files' bodies that names the file at
    /// `path` without linking it: its title or one of the aliases its
    /// `aliases` property gives it, as
    /// [`workspace_format::links::mention_ranges`] finds them. Search
    /// narrows the files to read, and the engine reads each one, so each
    /// mention holds the bytes on disk at its revision. The engine reads
    /// files that don't link to `path` first, at most 1,000 files in all,
    /// and reports at most [`MAX_UNLINKED_MENTION_SOURCES`] files, in path
    /// order. [`UnlinkedMentions::complete`] says whether it stopped at
    /// either limit. A file the engine can't read is left out, and so are
    /// the files in the Chats folder.
    pub fn unlinked_mentions(&self, path: &str) -> Result<UnlinkedMentions> {
        const OPERATION: &str = "links_read";
        self.reconcile_if_needed()?;
        let names = self.link_names(path, OPERATION)?;
        let wanted_path = self.canonical_link_path(path);
        let (candidates, mut complete) = self
            .index
            .lock()
            .map_err(|_| lock_error(OPERATION))?
            .mention_candidates(&names, path, &names_of(&wanted_path), MAX_MENTION_READS)?;
        let wanted: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut found = Vec::new();
        let mut sources = 0;
        for source in candidates {
            if sources == MAX_UNLINKED_MENTION_SOURCES {
                complete = false;
                break;
            }
            let Some(file) = self.read_link_file(&source, OPERATION) else {
                continue;
            };
            let ranges = mention_ranges(&file.text, &wanted);
            if ranges.is_empty() {
                continue;
            }
            sources += 1;
            found.extend(ranges.into_iter().map(|range| UnlinkedMention {
                source: source.clone(),
                revision: file.revision.clone(),
                text: file.text[range.clone()].to_owned(),
                range,
            }));
        }
        // Candidates come with the files that link to `path` last; the
        // sort keeps each file's mentions in order.
        found.sort_by(|left, right| left.source.cmp(&right.source));
        Ok(UnlinkedMentions {
            mentions: found,
            complete,
        })
    }

    /// The names that mention the file at `path`: its title, and the
    /// aliases its `aliases` property gives a Markdown file. Fails when
    /// no file is at `path`.
    fn link_names(&self, path: &str, operation: &str) -> Result<Vec<String>> {
        let file = resolve_for_write(&self.root, path, operation)?;
        ensure_downloaded(&file, path, operation)?;
        if !file.is_file() {
            return Err(CoreError::validation(
                "link_target_missing",
                "The file no longer exists",
                operation,
            ));
        }
        let canonical_path = self.canonical_link_path(path);
        let mut names = vec![link_title(&canonical_path).to_owned()];
        if is_markdown_path(path)
            && let LinkRead::File(file) = self.load_link_file(path, operation)?
        {
            let properties = match markdown::parse_markdown(path, &file.bytes) {
                ParsedMarkdown::Managed(object) => Some(object.properties),
                ParsedMarkdown::Unmanaged { frontmatter, .. } => frontmatter,
                ParsedMarkdown::Malformed { .. } => None,
            };
            names.extend(properties.as_ref().map(aliases).unwrap_or_default());
        }
        Ok(names)
    }

    /// The link targets, with the file at `path` among them when it is a
    /// file of another kind than Markdown, which the index doesn't list.
    fn link_targets_with(&self, path: &str, operation: &str) -> Result<Arc<LinkTargets>> {
        let file = resolve_for_write(&self.root, path, operation)?;
        let targets = self.link_targets()?;
        let canonical = self.canonical_link_path(path);
        if !is_markdown_path(path) && !targets.contains(&canonical) && file.is_file() {
            let mut targets = LinkTargets::clone(&targets);
            targets.insert(&canonical);
            return Ok(Arc::new(targets));
        }
        Ok(targets)
    }

    /// The file of another kind than Markdown that `target`, written in
    /// the file at `source`, names by its path from `source`'s folder or
    /// from the top of the workspace, if one is there.
    pub(super) fn attachment_at(&self, source: &str, target: &str) -> Option<String> {
        let target = self.canonical_link_target(target);
        let wanted = link_path(&target);
        let wanted = wanted.trim_start_matches('/');
        if wanted.is_empty() || is_markdown_path(wanted) || Path::new(wanted).extension().is_none()
        {
            return None;
        }
        let source = self.canonical_link_path(source);
        let folder = source.rfind('/').map_or("", |cut| &source[..cut]);
        let mut candidates = Vec::new();
        if !link_path(&target).starts_with('/') && !folder.is_empty() {
            candidates.push(format!("{folder}/{wanted}"));
        }
        candidates.push(wanted.to_owned());
        candidates.into_iter().find_map(|candidate| {
            let mut parts: Vec<&str> = Vec::new();
            for part in candidate.split('/') {
                match part {
                    "" | "." => {}
                    ".." => {
                        parts.pop()?;
                    }
                    part => parts.push(part),
                }
            }
            let normalized = parts.join("/");
            let local = self.sync_local_path(&normalized);
            resolve_for_write(&self.root, &local, "links_read")
                .is_ok_and(|file| std::fs::symlink_metadata(&file).is_ok_and(|meta| meta.is_file()))
                .then(|| self.local_link_path(&normalized))
        })
    }

    /// The Markdown file at `source`, or `None` when the engine can't read
    /// it, as when only the cloud holds it, or when it's larger than
    /// [`MAX_LINK_READ_BYTES`] or not UTF-8.
    fn read_link_file(&self, source: &str, operation: &str) -> Option<LinkFile> {
        match self.load_link_file(source, operation) {
            Ok(LinkRead::File(file)) => Some(file),
            _ => None,
        }
    }

    /// The Markdown file at `path`, read from disk.
    fn load_link_file(&self, path: &str, operation: &str) -> Result<LinkRead> {
        let file = resolve_for_write(&self.root, path, operation)?;
        let metadata = std::fs::symlink_metadata(&file)
            .map_err(|error| CoreError::io(error, operation, Some(path)))?;
        if metadata.len() > MAX_LINK_READ_BYTES {
            return Ok(LinkRead::TooLarge);
        }
        let bytes = read_downloaded(&file, path, operation)?;
        if bytes.len() as u64 > MAX_LINK_READ_BYTES {
            return Ok(LinkRead::TooLarge);
        }
        Ok(LinkFile::new(bytes).map_or(LinkRead::NotText, LinkRead::File))
    }

    /// Test hook: run `hook` with each file's path before a link rewrite
    /// writes it, as another app's edit would land.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn set_link_rewrite_hook(&self, hook: Option<LinkRewriteHook>) {
        if let Ok(mut slot) = self.link_rewrite_hook.lock() {
            *slot = hook;
        }
    }

    /// Note that the Markdown file at `from` is now at `to`, so its links
    /// follow on the next [`Self::follow_moved_links`].
    pub(super) fn note_moved_links(&self, moves: impl IntoIterator<Item = (String, String)>) {
        if let Ok(mut pending) = self.moved_links.lock() {
            pending.extend(
                moves
                    .into_iter()
                    .filter(|(from, to)| from != to && is_markdown_path(to)),
            );
        }
    }

    /// Note that the folder at `from` is now at `to`, for each Markdown
    /// file in it.
    pub(super) fn note_moved_folder(&self, from: &str, to: &str) {
        let Ok(paths) = self
            .index
            .lock()
            .map_err(|_| lock_error("links_read"))
            .and_then(|index| index.markdown_paths())
        else {
            return;
        };
        let prefix = format!("{to}/");
        let moves = paths.into_iter().filter_map(|path| {
            let rest = path.strip_prefix(&prefix)?;
            Some((format!("{from}/{rest}"), path))
        });
        self.note_moved_links(moves.collect::<Vec<_>>());
    }

    /// Rewrite the links that led to each file moved since the last call,
    /// so they lead to it where it is now. A file that changed while Noura
    /// rewrote it keeps its bytes and joins the workspace's problems.
    /// Never fails the change that moved the files: a rewrite that can't
    /// finish is logged.
    pub(super) fn follow_moved_links(&self) {
        // The next change that ends without the lock follows them.
        if holds_write_lock() {
            return;
        }
        let moves = match self.moved_links.lock() {
            Ok(mut pending) => std::mem::take(&mut *pending),
            Err(_) => return,
        };
        if moves.is_empty() {
            return;
        }
        if let Err(error) = self.rewrite_links(&moves) {
            tracing::warn!(code = %error.code, "links to moved files weren't all updated");
        }
    }

    fn rewrite_links(&self, moves: &[(String, String)]) -> Result<()> {
        const OPERATION: &str = "links_rewrite";
        // A chain of moves, as `A` to `B` then `B` to `C`, counts once.
        let mut moved: BTreeMap<String, String> = BTreeMap::new();
        for (from, to) in moves {
            let earliest = moved
                .iter()
                .find(|(_, now)| *now == from)
                .map(|(first, _)| first.clone());
            match earliest {
                Some(first) => {
                    moved.insert(first, to.clone());
                }
                None => {
                    moved.insert(from.clone(), to.clone());
                }
            }
        }
        moved.retain(|from, to| from != to);
        if moved.is_empty() {
            return Ok(());
        }
        let mut moved: BTreeMap<String, String> = moved
            .into_iter()
            .map(|(from, to)| {
                (
                    self.canonical_link_path(&from),
                    self.canonical_link_path(&to),
                )
            })
            .collect();
        let (now_paths_local, sources, typed_after) = {
            let index = self.index.lock().map_err(|_| lock_error(OPERATION))?;
            let mut paths = index.markdown_paths()?;
            // The files attached to a chat move with its folder. They hold
            // no ID, so its `chat.md` tells where they went.
            let chats: Vec<(String, String)> = moved
                .iter()
                .filter_map(|(from, to)| {
                    let from = from.strip_suffix("chat.md")?;
                    let to = to.strip_suffix("chat.md")?;
                    Some((format!("{from}files/"), format!("{to}files/")))
                })
                .collect();
            if !chats.is_empty() {
                for path in index.file_paths()? {
                    let canonical = self.canonical_link_path(&path);
                    for (from, to) in &chats {
                        if let Some(rest) = canonical.strip_prefix(to.as_str()) {
                            moved.insert(format!("{from}{rest}"), canonical.clone());
                            if !paths.contains(&path) {
                                paths.push(path.clone());
                            }
                        }
                    }
                }
            }
            let names: Vec<String> = moved.keys().flat_map(|from| names_of(from)).collect();
            let typed = self.typed_targets(&index)?;
            let mut sources = Vec::new();
            for (source, _, links) in index.link_sources(&names)? {
                let source_type = index.object_type_at(&source)?;
                sources.push((source, source_type, links));
            }
            (paths, sources, typed)
        };
        let now_paths: Vec<String> = now_paths_local
            .iter()
            .map(|path| self.canonical_link_path(path))
            .collect();
        let back: HashMap<&str, &str> = moved
            .iter()
            .map(|(from, to)| (to.as_str(), from.as_str()))
            .collect();
        let before = LinkTargets::new(
            now_paths
                .iter()
                .map(|path| back.get(path.as_str()).copied().unwrap_or(path)),
        );
        let after = LinkTargets::new(now_paths.iter().map(String::as_str));
        let typed_before =
            typed_after.moved(|path| back.get(path).copied().unwrap_or(path).to_owned());
        for (source, source_type, links) in sources {
            let source_type = source_type.as_deref();
            // Where each link stands matters only in an object with
            // properties that expect a type: elsewhere the same link leads
            // to the same file wherever it stands.
            let links: Vec<(LinkPlace, String)> = if typed_after.has(source_type) {
                let Some(file) = self.read_link_file(&source, OPERATION) else {
                    continue;
                };
                let (_, links) = file_links(&source, &file);
                links
                    .into_iter()
                    .map(|link| (link.place, link.target))
                    .collect()
            } else {
                links
                    .into_iter()
                    .map(|target| (LinkPlace::Body, target))
                    .collect()
            };
            let source_canonical = self.canonical_link_path(&source);
            let was = back
                .get(source_canonical.as_str())
                .copied()
                .unwrap_or(&source_canonical);
            let mut renames = Renames::default();
            let mut kept = None;
            for (place, target) in links {
                let target_canonical = self.canonical_link_target(&target);
                let Some(old) =
                    typed_before.resolve(&before, was, source_type, &place, &target_canonical)
                else {
                    continue;
                };
                let Some(new) = moved.get(&old) else {
                    continue;
                };
                if typed_after
                    .resolve(
                        &after,
                        &source_canonical,
                        source_type,
                        &place,
                        &target_canonical,
                    )
                    .as_deref()
                    == Some(new.as_str())
                {
                    continue;
                }
                let link = after.link_for(&source_canonical, new);
                if !target_canonical.contains(link.as_str()) && self.names_to_more(new, &source) {
                    kept.get_or_insert(StaleLink {
                        target,
                        moved_to: new.clone(),
                    });
                    continue;
                }
                match place {
                    LinkPlace::Property(property)
                        if typed_after.expects(source_type, &property) =>
                    {
                        renames.typed.insert((property, target), link);
                    }
                    _ => {
                        renames.anywhere.insert(target, link);
                    }
                }
            }
            if let (Some(kept), Ok(mut stale)) = (&kept, self.stale_links.lock()) {
                stale.insert(source.clone(), kept.clone());
            }
            renames.expecting = typed_after.expecting(source_type);
            if renames.is_empty() {
                continue;
            }
            let (target, moved_to) = renames.first();
            match self.rewrite_file_links(&source, &renames) {
                Ok(()) => {
                    if kept.is_none()
                        && let Ok(mut stale) = self.stale_links.lock()
                    {
                        stale.remove(&source);
                    }
                }
                Err(error) => {
                    tracing::warn!(code = %error.code, path = %source, "a file's links weren't updated");
                    if let Ok(mut stale) = self.stale_links.lock() {
                        stale.insert(source.clone(), StaleLink { target, moved_to });
                    }
                }
            }
        }
        Ok(())
    }

    /// Whether a link to the file at the canonical path `target`, written in
    /// the file at `source`, shows its name to someone who can't read it.
    fn names_to_more(&self, target: &str, source: &str) -> bool {
        self.sources_of(&self.sync_local_path(target))
            .iter()
            .any(|from| self.reaches_more(from, source))
    }

    /// Give each link in the file at `source` whose target `renames` names
    /// its new target, writing the file only if it still holds the bytes
    /// read here. Of a chat's messages, only settled Markdown ones change:
    /// a tool's JSON records what it was given and returned, and a run
    /// still finishes a message in progress at the revision it began.
    fn rewrite_file_links(&self, source: &str, renames: &Renames) -> Result<()> {
        const OPERATION: &str = "links_rewrite";
        let path = resolve_for_write(&self.root, source, OPERATION)?;
        let _guard = self.write_lock(OPERATION)?;
        let mut bytes = read_downloaded(&path, source, OPERATION)?;
        if is_chat_message(source, &bytes) {
            // A change to the chat that a crash cut short finishes first:
            // its replay would take a rewritten message for your edit.
            self.replay_chat_mutations_unlocked()?;
            bytes = read_downloaded(&path, source, OPERATION)?;
            if !crate::chat::takes_new_links(source, &bytes) {
                return Ok(());
            }
        }
        let read_revision = markdown::revision(&bytes);
        let next = match rewritten_links(source, &bytes, renames) {
            Ok(Some(next)) => next,
            Ok(None) => return Ok(()),
            Err(()) => {
                return Err(CoreError::validation(
                    "links_unwritable",
                    "The file's links can't be rewritten without changing other text",
                    OPERATION,
                ));
            }
        };
        #[cfg(any(test, feature = "test-hooks"))]
        if let Ok(hook) = self.link_rewrite_hook.lock()
            && let Some(hook) = hook.as_ref()
        {
            hook(source);
        }
        self.expect_own_write(source, Some(&markdown::revision(&next)));
        atomic_write_checked(
            &self.root,
            Path::new(source),
            &next,
            Some(&read_revision),
            OPERATION,
        )
        .inspect_err(|_| self.forget_own_write(source))?;
        self.wrote_typed(source);
        if let Err(error) = self.reconcile_paths(&[source.to_owned()], EventSource::Application) {
            tracing::warn!(code = %error.code, "the index couldn't follow a link rewrite");
            self.dirty.store(true, Ordering::SeqCst);
        }
        self.emit(
            "file:changed",
            EventSource::Application,
            serde_json::json!({ "paths": [source] }),
        );
        Ok(())
    }

    /// The files whose links Noura couldn't update and that still hold
    /// them, as problems.
    pub(super) fn stale_link_diagnostics(&self) -> Vec<crate::Diagnostic> {
        let Ok(mut stale) = self.stale_links.lock() else {
            return Vec::new();
        };
        if stale.is_empty() {
            return Vec::new();
        }
        if let Ok(index) = self.index.lock() {
            let names: Vec<String> = stale
                .values()
                .map(|link| workspace_format::links::link_name(&link.target))
                .collect();
            if let Ok(sources) = index.link_sources(&names) {
                let held: HashSet<(String, String)> = sources
                    .into_iter()
                    .flat_map(|(path, _, targets)| {
                        targets
                            .into_iter()
                            .map(move |target| (path.clone(), target))
                    })
                    .collect();
                stale.retain(|path, link| held.contains(&(path.clone(), link.target.clone())));
            }
        }
        stale
            .iter()
            .map(|(path, link)| crate::Diagnostic {
                code: "stale_link".into(),
                message: format!(
                    "Links to {} weren't updated: the file changed, or the new link \
                     can't stand where the old one did",
                    link.moved_to
                ),
                relative_path: Some(path.clone()),
                object_id: None,
            })
            .collect()
    }
}

/// Whether the file at `source`, holding `bytes`, is a chat's message.
fn is_chat_message(source: &str, bytes: &[u8]) -> bool {
    matches!(
        markdown::parse_markdown(source, bytes),
        ParsedMarkdown::Managed(object) if object.object_type == "chat-message"
    )
}

/// The new target of each link to a moved file in one file.
#[derive(Default)]
struct Renames {
    /// By old target, wherever the link stands but in `expecting`.
    anywhere: HashMap<String, String>,
    /// By property and old target, in the properties that expect a type:
    /// `[[Garden]]` there may lead to another file than in the body.
    typed: HashMap<(String, String), String>,
    /// The properties that expect a type.
    expecting: Vec<String>,
}

impl Renames {
    fn is_empty(&self) -> bool {
        self.anywhere.is_empty() && self.typed.is_empty()
    }

    /// The new target of the link `target` in `property`, or in the body.
    fn get(&self, property: Option<&str>, target: &str) -> Option<String> {
        match property {
            Some(property) if self.expecting.iter().any(|name| name == property) => self
                .typed
                .get(&(property.to_owned(), target.to_owned()))
                .cloned(),
            _ => self.anywhere.get(target).cloned(),
        }
    }

    /// One old target and its new one, to name in a problem.
    fn first(&self) -> (String, String) {
        self.anywhere
            .iter()
            .chain(self.typed.iter().map(|((_, target), link)| (target, link)))
            .next()
            .map(|(target, link)| (target.clone(), link.clone()))
            .unwrap_or_default()
    }
}

/// The top-level property whose value holds the byte `at` of a file's
/// frontmatter, read line by line.
fn property_at(text: &str, at: usize) -> Option<&str> {
    let line_end = text[at..].find('\n').map_or(text.len(), |end| at + end);
    text[..line_end].lines().rev().find_map(|line| {
        let key = line.split_once(':')?.0;
        let indented = line.starts_with([' ', '\t', '-', '#']);
        (!indented).then(|| key.trim().trim_matches(['"', '\'']))
    })
}

fn is_markdown_path(path: &str) -> bool {
    path.rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("md"))
}

/// The links in the Markdown `file` at `source`: those in its body in
/// order, with their ranges in its text, then those in its properties by
/// property name. A file whose frontmatter Noura can't read has body links
/// only, as the index reads it. The type of the object the file holds, if
/// it holds one, comes first.
fn file_links(source: &str, file: &LinkFile) -> (Option<String>, Vec<OutgoingLink>) {
    let text = &file.text;
    let start = workspace_format::body_start(text);
    let body = &text[start..];
    let mut links: Vec<OutgoingLink> = body_links(body)
        .into_iter()
        .map(|link| OutgoingLink {
            target: body[link.target].to_owned(),
            fragment: link.fragment.map(|range| body[range].to_owned()),
            resolved: None,
            embed: link.embed,
            place: LinkPlace::Body,
            range: Some(start + link.whole.start..start + link.whole.end),
        })
        .collect();
    let (source_type, properties) = match markdown::parse_markdown(source, &file.bytes) {
        ParsedMarkdown::Managed(object) => (Some(object.object_type), Some(object.properties)),
        ParsedMarkdown::Unmanaged { frontmatter, .. } => (None, frontmatter),
        ParsedMarkdown::Malformed { .. } => (None, None),
    };
    for (name, value) in properties.iter().flatten() {
        let items: Vec<&str> = match value {
            serde_json::Value::String(item) => vec![item],
            serde_json::Value::Array(items) => {
                items.iter().filter_map(serde_json::Value::as_str).collect()
            }
            _ => Vec::new(),
        };
        for item in items {
            let Some(target) = property_link(item) else {
                continue;
            };
            let item = item.trim();
            let fragment = body_links(item)
                .into_iter()
                .next()
                .and_then(|link| link.fragment)
                .map(|range| item[range].to_owned());
            links.push(OutgoingLink {
                target: target.to_owned(),
                fragment,
                resolved: None,
                embed: false,
                place: LinkPlace::Property(name.clone()),
                range: None,
            });
        }
    }
    (source_type, links)
}

/// The bytes of the Markdown file at `source`, holding `bytes` now, with
/// the links `renames` names rewritten, or `None` when none changes.
/// Everything else keeps its bytes: the text changes only where a link's
/// target stands. When that would change a property in another way, as a
/// title with a quote in single-quoted YAML would, a managed object's
/// frontmatter is written again instead, and any other file, or one that
/// isn't UTF-8, is an error.
fn rewritten_links(
    source: &str,
    bytes: &[u8],
    renames: &Renames,
) -> std::result::Result<Option<Vec<u8>>, ()> {
    let text = std::str::from_utf8(bytes).map_err(|_| ())?;
    let body = workspace_format::body_start(text);
    let next = rewrite_links_at(text, |at, target| {
        let property = (at < body).then(|| property_at(text, at)).flatten();
        renames.get(property, target)
    });
    let Some(next) = next else {
        return Ok(None);
    };
    let parsed = markdown::parse_markdown(source, bytes);
    let expected = expected_after(&parsed, renames);
    let reparsed = markdown::parse_markdown(source, next.as_bytes());
    if same_content(&expected, &reparsed) {
        return Ok(Some(next.into_bytes()));
    }
    match expected {
        ParsedMarkdown::Managed(object) => workspace_format::serialize_object_over(bytes, &object)
            .map(Some)
            .map_err(|_| ()),
        _ => Err(()),
    }
}

/// What `parsed` holds once each link `rename` renames takes its new
/// target.
fn expected_after(parsed: &ParsedMarkdown, renames: &Renames) -> ParsedMarkdown {
    let body = |text: &str| {
        rewrite_body_links(text, |target| renames.get(None, target))
            .unwrap_or_else(|| text.to_owned())
    };
    let properties = |values: &BTreeMap<String, serde_json::Value>| {
        values
            .iter()
            .map(|(key, value)| {
                let next =
                    rewrite_property_links(value, &mut |target| renames.get(Some(key), target));
                (key.clone(), next.unwrap_or_else(|| value.clone()))
            })
            .collect::<BTreeMap<_, _>>()
    };
    match parsed {
        ParsedMarkdown::Managed(object) => {
            let mut object = object.clone();
            object.body = body(&object.body);
            object.properties = properties(&object.properties);
            ParsedMarkdown::Managed(object)
        }
        ParsedMarkdown::Unmanaged {
            title,
            body: text,
            frontmatter,
        } => ParsedMarkdown::Unmanaged {
            title: title.clone(),
            body: body(text),
            frontmatter: frontmatter.as_ref().map(properties),
        },
        ParsedMarkdown::Malformed {
            title,
            body: text,
            error,
        } => ParsedMarkdown::Malformed {
            title: title.clone(),
            body: body(text),
            error: error.clone(),
        },
    }
}

fn same_content(left: &ParsedMarkdown, right: &ParsedMarkdown) -> bool {
    match (left, right) {
        (ParsedMarkdown::Managed(left), ParsedMarkdown::Managed(right)) => {
            left.id == right.id
                && left.object_type == right.object_type
                && left.body == right.body
                && left.properties == right.properties
                && left.created == right.created
                && left.updated == right.updated
        }
        (
            ParsedMarkdown::Unmanaged {
                body: left_body,
                frontmatter: left_frontmatter,
                ..
            },
            ParsedMarkdown::Unmanaged {
                body: right_body,
                frontmatter: right_frontmatter,
                ..
            },
        ) => left_body == right_body && left_frontmatter == right_frontmatter,
        (
            ParsedMarkdown::Malformed {
                body: left_body, ..
            },
            ParsedMarkdown::Malformed {
                body: right_body, ..
            },
        ) => left_body == right_body,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_targets_are_listed_again_only_after_the_index_changes() {
        let workspace = tempfile::tempdir().unwrap();
        let app_data = tempfile::tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        engine.create_file("Garden.md", b"# Garden\n").unwrap();
        let first = engine.link_targets().unwrap();
        assert!(Arc::ptr_eq(&first, &engine.link_targets().unwrap()));
        assert_eq!(
            engine.resolve_link(None, "Garden").unwrap().as_deref(),
            Some("Garden.md")
        );

        engine.create_file("Seeds.md", b"# Seeds\n").unwrap();
        let second = engine.link_targets().unwrap();
        assert!(!Arc::ptr_eq(&first, &second));
        assert_eq!(
            engine.resolve_link(None, "Seeds").unwrap().as_deref(),
            Some("Seeds.md")
        );

        // Another process, such as the MCP server, indexes a file through
        // its own connection.
        let mut other = IndexStore::open(engine.index_path()).unwrap();
        let bytes = b"# Shed\n";
        other
            .upsert_markdown(
                "Shed.md",
                bytes,
                FileStamp::default(),
                &markdown::parse_markdown("Shed.md", bytes),
            )
            .unwrap();
        assert!(!Arc::ptr_eq(&second, &engine.link_targets().unwrap()));
        assert_eq!(
            engine.resolve_link(None, "Shed").unwrap().as_deref(),
            Some("Shed.md")
        );

        // The other connection stays open through the rebuild.
        engine.rebuild_index().unwrap();
        assert_eq!(engine.resolve_link(None, "Shed").unwrap(), None);
        drop(other);
    }

    #[test]
    fn a_link_to_an_object_names_the_file_the_index_holds_it_in() {
        let workspace = tempfile::tempdir().unwrap();
        let app_data = tempfile::tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        let created = engine
            .create_object(crate::CreateObjectInput {
                object_type: "note".into(),
                title: "Plan".into(),
                body: String::new(),
                relative_path: Some("Garden/Plan.md".into()),
                properties: BTreeMap::new(),
            })
            .unwrap();
        assert_eq!(
            engine.link_to_object(&created.value.id).unwrap(),
            "[[Plan]]"
        );
        engine.move_file("Garden/Plan.md", "Yard/Plan.md").unwrap();
        engine
            .create_file("Garden/Plan.md", b"# Another plan\n")
            .unwrap();
        assert_eq!(
            engine.link_to_object(&created.value.id).unwrap(),
            "[[Yard/Plan]]"
        );
        let error = engine.link_to_object(&new_object_id("note")).unwrap_err();
        assert_eq!(error.code, "object_not_found");
    }

    #[test]
    fn links_resolve_canonical_targets_to_windows_aliases_and_write_canonical_targets() {
        let workspace = tempfile::tempdir().unwrap();
        let app_data = tempfile::tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        engine.set_windows_sync_names(true);
        engine
            .write_synced(
                "Notes/HEC: Lecture.md",
                b"# Lecture\n",
                &crate::SyncedExpect::Absent,
            )
            .unwrap();
        engine
            .write_synced(
                "Notes/Source.md",
                b"# Source\n\n[[HEC: Lecture]]\n![[../PDFs/diagram?.png]]\n",
                &crate::SyncedExpect::Absent,
            )
            .unwrap();
        engine
            .write_synced("PDFs/diagram?.png", b"png", &crate::SyncedExpect::Absent)
            .unwrap();
        let target_local = engine.sync_local_path("Notes/HEC: Lecture.md");
        let source_local = "Notes/Source.md";
        assert_eq!(
            engine
                .resolve_link(Some(source_local), "HEC: Lecture")
                .unwrap()
                .as_deref(),
            Some(target_local.as_str())
        );
        assert_eq!(
            engine
                .resolve_link(Some(source_local), &target_local)
                .unwrap()
                .as_deref(),
            Some(target_local.as_str())
        );
        assert_eq!(
            engine
                .link_to_path(Some(source_local), &target_local)
                .unwrap(),
            "[[HEC: Lecture]]"
        );
        assert_eq!(
            engine.backlinks(&target_local).unwrap(),
            vec![source_local.to_owned()]
        );
        let details = engine.backlink_details(&target_local).unwrap();
        assert_eq!(details.len(), 1);
        assert_eq!(details[0].source, source_local);
        let outgoing = engine.outgoing_links(source_local).unwrap();
        assert_eq!(outgoing[0].resolved.as_deref(), Some(target_local.as_str()));
        let asset_local = engine.sync_local_path("PDFs/diagram?.png");
        assert_eq!(outgoing[1].resolved.as_deref(), Some(asset_local.as_str()));
        let (asset, bytes) = engine
            .read_local_asset(source_local, "../PDFs/diagram?.png", 1024)
            .unwrap();
        assert_eq!(asset, asset_local);
        assert_eq!(bytes, b"png");
        // A moved file rewrites its links to canonical target names.
        engine
            .move_file(
                &target_local,
                &engine.sync_local_path("Notes/HEC: Moved.md"),
            )
            .unwrap();
        let source = engine.read_raw_markdown(source_local).unwrap();
        assert!(source.body.contains("[[HEC: Moved]]"), "{}", source.body);
    }
}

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
//! at the revision they report. Their ranges, and the range
//! [`WorkspaceEngine::link_mention`] takes, are byte ranges of the file's
//! text as [`WorkspaceEngine::read_raw_markdown`] gives it: frontmatter
//! included, without a byte-order mark, and with LF for each CRLF. The
//! editor works in that text, so a range stays put in a CRLF file.
//!
//! These reads keep the files they read in memory, at most 64 MB of text,
//! so the Links panel can draw again without reading them again. A read
//! uses a file it kept only while the index records the same revision for
//! it, or [`WorkspaceEngine::link_text`] names that revision, and the file
//! on disk keeps the size and modification time it had, so it reads a
//! file again once it changes. Files stay canonical.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

use workspace_format::links::{
    LinkTargets, aliases, body_links, in_table, link, link_path, link_title, mention_ranges,
    names_of, property_link, rewrite_body_links, rewrite_property_links,
};

use super::link_memo::LinkFile;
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
    /// The revision of the file's bytes, to pass to
    /// [`WorkspaceEngine::link_mention`].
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

/// A Markdown file as a link read finds it.
enum LinkRead {
    File(Arc<LinkFile>),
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
    /// The workspace's Markdown files, ready to resolve links against.
    pub fn link_targets(&self) -> Result<LinkTargets> {
        self.reconcile_if_needed()?;
        let paths = self
            .index
            .lock()
            .map_err(|_| lock_error("links_read"))?
            .markdown_paths()?;
        Ok(LinkTargets::new(paths.iter().map(String::as_str)))
    }

    /// The file that `link`, written in the file at `source` or at the top
    /// of the workspace when `source` is `None`, leads to. `link` may be
    /// written with its brackets, `[[Garden]]`, or without, `Garden`.
    pub fn resolve_link(&self, source: Option<&str>, link: &str) -> Result<Option<String>> {
        let target = workspace_format::links::property_link(link).unwrap_or(link);
        Ok(self.link_targets()?.resolve(source.unwrap_or(""), target))
    }

    /// The link Noura writes for the file at `path` from the file at
    /// `source`, or from the top of the workspace: `[[Title]]`, or
    /// `[[Folder/Title]]` when another file shares the title.
    pub fn link_to_path(&self, source: Option<&str>, path: &str) -> Result<String> {
        Ok(link(
            &self.link_targets()?.link_for(source.unwrap_or(""), path),
        ))
    }

    /// The link Noura writes for the object with the stable ID `id`.
    pub fn link_to_object(&self, id: &str) -> Result<String> {
        let path = self.read_object(id)?.relative_path;
        self.link_to_path(None, &path)
    }

    /// The Markdown files with a link that leads to the file at `path`, in
    /// path order. The index finds them, so a rebuilt index finds the same.
    pub fn backlinks(&self, path: &str) -> Result<Vec<String>> {
        let targets = self.link_targets()?;
        let sources = self
            .index
            .lock()
            .map_err(|_| lock_error("links_read"))?
            .link_sources(&names_of(path))?;
        Ok(sources
            .into_iter()
            .filter(|(source, _, links)| {
                source != path
                    && links
                        .iter()
                        .any(|target| targets.resolve(source, target).as_deref() == Some(path))
            })
            .map(|(source, ..)| source)
            .collect())
    }

    /// The Markdown files that link to the file at `path`, as
    /// [`backlinks`](Self::backlinks) finds them, each with the links it
    /// holds now. The engine reads each file and keeps the links that
    /// lead to `path` from it, in its body and its properties. Links in
    /// code and a file's links to itself don't count. A file the engine
    /// can't read, such as one only the cloud holds, is left out. `path`
    /// may name a file of any kind, such as a PDF; the index lists only
    /// Markdown files, so a link that another file of the same name would
    /// take counts for this one.
    pub fn backlink_details(&self, path: &str) -> Result<Vec<Backlink>> {
        const OPERATION: &str = "links_read";
        let targets = self.link_targets_with(path, OPERATION)?;
        let sources = self
            .index
            .lock()
            .map_err(|_| lock_error(OPERATION))?
            .link_sources(&names_of(path))?;
        let mut found = Vec::new();
        for (source, indexed, _) in sources {
            if source == path {
                continue;
            }
            let Some(file) = self.read_link_file(&source, Some(&indexed), OPERATION) else {
                continue;
            };
            let mentions: Vec<LinkMention> = file_links(&source, &file)
                .into_iter()
                .filter(|link| targets.resolve(&source, &link.target).as_deref() == Some(path))
                .map(|link| LinkMention {
                    place: link.place,
                    range: link.range,
                })
                .collect();
            if !mentions.is_empty() {
                found.push(Backlink {
                    source,
                    revision: file.revision.clone(),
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
        let indexed = self.indexed_revision(path, OPERATION)?;
        let file = match self.load_link_file(path, indexed.as_deref(), OPERATION)? {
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
        let mut links = file_links(path, &file);
        for link in &mut links {
            link.resolved = targets
                .resolve(path, &link.target)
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
    /// either limit. A file the engine can't read is left out.
    pub fn unlinked_mentions(&self, path: &str) -> Result<UnlinkedMentions> {
        const OPERATION: &str = "links_read";
        self.reconcile_if_needed()?;
        let names = self.link_names(path, OPERATION)?;
        let (candidates, mut complete) = self
            .index
            .lock()
            .map_err(|_| lock_error(OPERATION))?
            .mention_candidates(&names, path, &names_of(path), MAX_MENTION_READS)?;
        let wanted: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut found = Vec::new();
        let mut sources = 0;
        for (source, indexed) in candidates {
            if sources == MAX_UNLINKED_MENTION_SOURCES {
                complete = false;
                break;
            }
            let Some(file) = self.read_link_file(&source, Some(&indexed), OPERATION) else {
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

    /// Turn the unlinked mention at `range` in the Markdown file at
    /// `source` into a link to the file at `target`, and return the
    /// file's new revision. The link is the one Noura writes for
    /// `target` from `source`, as `[[Garden]]` when the mention's text is
    /// that link's text, and with the text as its label otherwise, as
    /// `[[Garden|garden]]`, or `[[Garden\|garden]]` in a table row, as
    /// [`workspace_format::links::in_table`] finds it, so the `|` doesn't
    /// split the cell. Every other byte stays as it is, the file's line
    /// endings and byte-order mark included.
    ///
    /// `range` is a byte range of the file's text as
    /// [`read_raw_markdown`](Self::read_raw_markdown) gives its `body`:
    /// frontmatter included, without a byte-order mark, LF for each CRLF.
    /// `expected_revision` is the revision of the file's bytes, as
    /// [`UnlinkedMention::revision`] reports it.
    ///
    /// The file must still be at `expected_revision`, or the call fails
    /// with `revision_conflict`, and `range` must still be a mention of
    /// `target`'s title or one of its aliases, as
    /// [`unlinked_mentions`](Self::unlinked_mentions) reports them, or it
    /// fails with `mention_changed`. Returns once the bytes are durably on
    /// disk.
    pub fn link_mention(
        &self,
        source: &str,
        range: Range<usize>,
        expected_revision: &str,
        target: &str,
    ) -> Result<String> {
        const OPERATION: &str = "links_link_mention";
        let path = resolve_for_write(&self.root, source, OPERATION)?;
        if !is_markdown_path(source) {
            return Err(CoreError::validation(
                "mention_not_markdown",
                "Only Markdown files hold mentions",
                OPERATION,
            ));
        }
        if source == target {
            return Err(CoreError::validation(
                "mention_in_target",
                "A file's own text can't link to it",
                OPERATION,
            ));
        }
        let names = self.link_names(target, OPERATION)?;
        let targets = self.link_targets_with(target, OPERATION)?;
        let _guard = self.write_lock(OPERATION)?;
        self.collaboration_guard_file_mutation(source)?;
        let bytes = read_downloaded(&path, source, OPERATION)?;
        let read_revision = markdown::revision(&bytes);
        revision_matches(read_revision.clone(), expected_revision, OPERATION)?;
        let (text, layout) = workspace_format::raw_text::split_raw_bytes(&bytes).map_err(|_| {
            CoreError::new(
                "invalid_utf8",
                ErrorCategory::Parse,
                "The Markdown file is not UTF-8",
                OPERATION,
            )
        })?;
        let wanted: Vec<&str> = names.iter().map(String::as_str).collect();
        if !mention_ranges(&text, &wanted).contains(&range) {
            return Err(CoreError::new(
                "mention_changed",
                ErrorCategory::Conflict,
                "The text no longer mentions the file",
                OPERATION,
            ));
        }
        let mention = &text[range.clone()];
        let link_text = targets.link_for(source, target);
        if targets.resolve(source, &link_text).as_deref() != Some(target)
            || mention.contains(['[', ']', '|'])
        {
            return Err(CoreError::validation(
                "links_unwritable",
                "A link to this file can't stand in place of the text",
                OPERATION,
            ));
        }
        let written = if mention == link_text {
            link(&link_text)
        } else if in_table(&text, range.start) {
            format!("[[{link_text}\\|{mention}]]")
        } else {
            format!("[[{link_text}|{mention}]]")
        };
        let mut edited = String::with_capacity(text.len() + written.len());
        edited.push_str(&text[..range.start]);
        edited.push_str(&written);
        edited.push_str(&text[range.end..]);
        // The edit stays inside one line, so every line keeps its ending
        // and the file keeps its byte-order mark.
        let next = workspace_format::raw_text::compose_raw_bytes(&edited, &layout);
        let revision = markdown::revision(&next);
        self.expect_own_write(source, Some(&revision));
        atomic_write_checked(
            &self.root,
            Path::new(source),
            &next,
            Some(&read_revision),
            OPERATION,
        )
        .inspect_err(|_| self.forget_own_write(source))?;
        self.forget_link_file(source);
        if let Err(error) = self.reconcile_paths(&[source.to_owned()], EventSource::Application) {
            tracing::warn!(code = %error.code, "the index couldn't follow a linked mention");
            self.dirty.store(true, Ordering::SeqCst);
        }
        self.emit(
            "file:changed",
            EventSource::Application,
            serde_json::json!({ "paths": [source] }),
        );
        Ok(revision)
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
        let mut names = vec![link_title(path).to_owned()];
        if is_markdown_path(path) {
            let indexed = self.indexed_revision(path, operation)?;
            if let LinkRead::File(file) =
                self.load_link_file(path, indexed.as_deref(), operation)?
            {
                let properties = match markdown::parse_markdown(path, file.bytes()) {
                    ParsedMarkdown::Managed(object) => Some(object.properties),
                    ParsedMarkdown::Unmanaged { frontmatter, .. } => frontmatter,
                    ParsedMarkdown::Malformed { .. } => None,
                };
                names.extend(properties.as_ref().map(aliases).unwrap_or_default());
            }
        }
        Ok(names)
    }

    /// The link targets, with the file at `path` among them when it is a
    /// file of another kind than Markdown, which the index doesn't list.
    fn link_targets_with(&self, path: &str, operation: &str) -> Result<LinkTargets> {
        let file = resolve_for_write(&self.root, path, operation)?;
        let mut targets = self.link_targets()?;
        if !is_markdown_path(path) && !targets.contains(path) && file.is_file() {
            targets.insert(path);
        }
        Ok(targets)
    }

    /// The file of another kind than Markdown that `target`, written in
    /// the file at `source`, names by its path from `source`'s folder or
    /// from the top of the workspace, if one is there.
    fn attachment_at(&self, source: &str, target: &str) -> Option<String> {
        let wanted = link_path(target);
        let wanted = wanted.trim_start_matches('/');
        if wanted.is_empty() || is_markdown_path(wanted) || Path::new(wanted).extension().is_none()
        {
            return None;
        }
        let folder = source.rfind('/').map_or("", |cut| &source[..cut]);
        let mut candidates = Vec::new();
        if !link_path(target).starts_with('/') && !folder.is_empty() {
            candidates.push(format!("{folder}/{wanted}"));
        }
        candidates.push(wanted.to_owned());
        candidates.into_iter().find(|candidate| {
            resolve_for_write(&self.root, candidate, "links_read")
                .is_ok_and(|file| std::fs::symlink_metadata(&file).is_ok_and(|meta| meta.is_file()))
        })
    }

    /// The text of the Markdown file at `path`, as
    /// [`read_raw_markdown`](Self::read_raw_markdown) gives its `body`,
    /// when the file still holds `revision`, as a link read reports it.
    /// Comes from memory when a link read just read the file and it hasn't
    /// changed since, so drawing a link read's results needs no second
    /// read. `None` when the file holds another revision or the engine
    /// can't read it.
    pub fn link_text(&self, path: &str, revision: &str) -> Option<Arc<str>> {
        let file = self.read_link_file(path, Some(revision), "links_read")?;
        (file.revision == revision).then(|| file.text.clone())
    }

    /// The Markdown file at `source`, or `None` when the engine can't read
    /// it, as when only the cloud holds it, or when it's larger than
    /// [`MAX_LINK_READ_BYTES`] or not UTF-8. `expected` is the revision
    /// the file should hold, as the index records it.
    fn read_link_file(
        &self,
        source: &str,
        expected: Option<&str>,
        operation: &str,
    ) -> Option<Arc<LinkFile>> {
        match self.load_link_file(source, expected, operation) {
            Ok(LinkRead::File(file)) => Some(file),
            _ => None,
        }
    }

    /// The Markdown file at `path`, from memory when the engine read it at
    /// `expected` and it still has the size and modification time it had
    /// then, and from disk otherwise.
    fn load_link_file(
        &self,
        path: &str,
        expected: Option<&str>,
        operation: &str,
    ) -> Result<LinkRead> {
        let file = resolve_for_write(&self.root, path, operation)?;
        let metadata = std::fs::symlink_metadata(&file)
            .map_err(|error| CoreError::io(error, operation, Some(path)))?;
        if metadata.len() > MAX_LINK_READ_BYTES {
            return Ok(LinkRead::TooLarge);
        }
        let stamp = (metadata.len(), modified_ns(&metadata));
        if let Some(expected) = expected
            && let Some(found) = self
                .link_memo
                .lock()
                .ok()
                .and_then(|mut memo| memo.get(path, expected, stamp))
        {
            return Ok(LinkRead::File(found));
        }
        let bytes = read_downloaded(&file, path, operation)?;
        self.link_reads.fetch_add(1, Ordering::Relaxed);
        if bytes.len() as u64 > MAX_LINK_READ_BYTES {
            return Ok(LinkRead::TooLarge);
        }
        let Some(found) = LinkFile::new(bytes, stamp).map(Arc::new) else {
            return Ok(LinkRead::NotText);
        };
        if let Ok(mut memo) = self.link_memo.lock() {
            memo.insert(path, found.clone());
        }
        Ok(LinkRead::File(found))
    }

    /// The revision the index records for the Markdown file at `path`.
    fn indexed_revision(&self, path: &str, operation: &str) -> Result<Option<String>> {
        self.index
            .lock()
            .map_err(|_| lock_error(operation))?
            .file_revision(path)
    }

    /// Drop the file at `path` from the files link reads keep, after a
    /// write to it.
    fn forget_link_file(&self, path: &str) {
        if let Ok(mut memo) = self.link_memo.lock() {
            memo.forget(path);
        }
    }

    /// Test hook: how many files link reads have read from disk.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn link_file_reads_for_testing(&self) -> u64 {
        self.link_reads.load(Ordering::Relaxed)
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
        let (now_paths, sources) = {
            let index = self.index.lock().map_err(|_| lock_error(OPERATION))?;
            let names: Vec<String> = moved.keys().flat_map(|from| names_of(from)).collect();
            (index.markdown_paths()?, index.link_sources(&names)?)
        };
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
        for (source, _, links) in sources {
            let was = back.get(source.as_str()).copied().unwrap_or(&source);
            let mut renames: HashMap<String, String> = HashMap::new();
            for target in links {
                let Some(old) = before.resolve(was, &target) else {
                    continue;
                };
                let Some(new) = moved.get(&old) else {
                    continue;
                };
                if after.resolve(&source, &target).as_deref() == Some(new) {
                    continue;
                }
                renames.insert(target, after.link_for(&source, new));
            }
            if renames.is_empty() {
                continue;
            }
            let moved_to = renames.values().next().cloned().unwrap_or_default();
            match self.rewrite_file_links(&source, &renames) {
                Ok(()) => {
                    if let Ok(mut stale) = self.stale_links.lock() {
                        stale.remove(&source);
                    }
                }
                Err(error) => {
                    tracing::warn!(code = %error.code, path = %source, "a file's links weren't updated");
                    if let Ok(mut stale) = self.stale_links.lock() {
                        let target = renames.keys().next().cloned().unwrap_or_default();
                        stale.insert(source.clone(), StaleLink { target, moved_to });
                    }
                }
            }
        }
        Ok(())
    }

    /// Give each link in the file at `source` whose target `renames` names
    /// its new target, writing the file only if it still holds the bytes
    /// read here.
    fn rewrite_file_links(&self, source: &str, renames: &HashMap<String, String>) -> Result<()> {
        const OPERATION: &str = "links_rewrite";
        let path = resolve_for_write(&self.root, source, OPERATION)?;
        let _guard = self.write_lock(OPERATION)?;
        self.collaboration_guard_file_mutation(source)?;
        let bytes = read_downloaded(&path, source, OPERATION)?;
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
        self.forget_link_file(source);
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

fn is_markdown_path(path: &str) -> bool {
    path.rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("md"))
}

/// The links in the Markdown `file` at `source`: those in its body in
/// order, with their ranges in its text, then those in its properties by
/// property name. A file whose frontmatter Noura can't read has body links
/// only, as the index reads it.
fn file_links(source: &str, file: &LinkFile) -> Vec<OutgoingLink> {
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
    let properties = match markdown::parse_markdown(source, file.bytes()) {
        ParsedMarkdown::Managed(object) => Some(object.properties),
        ParsedMarkdown::Unmanaged { frontmatter, .. } => frontmatter,
        ParsedMarkdown::Malformed { .. } => None,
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
    links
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
    renames: &HashMap<String, String>,
) -> std::result::Result<Option<Vec<u8>>, ()> {
    let rename = |target: &str| renames.get(target).cloned();
    let text = std::str::from_utf8(bytes).map_err(|_| ())?;
    let Some(next) = rewrite_body_links(text, rename) else {
        return Ok(None);
    };
    let parsed = markdown::parse_markdown(source, bytes);
    let expected = expected_after(&parsed, &rename);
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
fn expected_after(
    parsed: &ParsedMarkdown,
    rename: &impl Fn(&str) -> Option<String>,
) -> ParsedMarkdown {
    let body = |text: &str| rewrite_body_links(text, rename).unwrap_or_else(|| text.to_owned());
    let properties = |values: &BTreeMap<String, serde_json::Value>| {
        values
            .iter()
            .map(|(key, value)| {
                let next = rewrite_property_links(value, &mut |target| rename(target));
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

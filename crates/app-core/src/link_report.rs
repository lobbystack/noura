//! The links around one file, as the Links plugin and AI tools read them:
//! the files that link to it, the links it holds, and the text in other
//! files that names it without a link. Each linking or mentioning file
//! comes with its title and revision, and each link or mention with a
//! snippet of the text around it, so every reader shows the same context.
//!
//! `local-core` finds the links and mentions; this module reads each file
//! that holds one and cuts the snippets. Every range is a byte range of the
//! file's text as [`local_core::WorkspaceEngine::read_raw_markdown`] gives
//! its `body`: frontmatter included, without a byte-order mark, with LF for
//! each CRLF.

#![allow(
    clippy::result_large_err,
    reason = "the plugin service maps local-core's structured CoreError, as local-core returns it"
)]

use std::ops::Range;
use std::sync::Arc;

use local_core::{CoreError, ErrorCategory, LinkPlace, WorkspaceEngine};
use serde::Serialize;

use crate::{AppError, EntryKind, Workspace, files::shown_name};

/// The most characters a snippet holds besides its highlight, unless the
/// highlight alone is longer.
pub const SNIPPET_CHARS: usize = 160;

/// A line shorter than this takes the other lines of its paragraph, as in
/// a paragraph wrapped by hand.
const SHORT_LINE_CHARS: usize = 60;

/// How far back a cut looks for a space, so it doesn't split a word.
const WORD_SLACK: usize = 16;

/// How often a report reads the links again when a file changes while it
/// reads them.
const READ_ATTEMPTS: usize = 3;

const OPERATION: &str = "links_read";

/// Text around a link or a mention: `before`, the link or mention itself,
/// then `after`. A side that was cut short starts or ends with `…`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Snippet {
    pub before: String,
    pub highlight: String,
    pub after: String,
}

/// A Markdown file that links to the file you asked about, as it is on
/// disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LinkingFile {
    pub path: String,
    /// The file's name as the file tree shows it: without `.md`.
    pub title: String,
    /// The revision of the file's bytes, whose text the ranges index.
    pub revision: String,
    /// Its links to the file: body links in order, then property links by
    /// property name.
    pub links: Vec<IncomingLink>,
}

/// A link to the file you asked about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IncomingLink {
    pub place: LinkPlace,
    /// The whole link, from `[[` or the `!` of an embed through `]]`.
    /// `None` for a link in a property.
    pub range: Option<Range<usize>>,
    /// The link in its line. `None` for a link in a property, and for a
    /// file that kept changing while the report read it.
    pub snippet: Option<Snippet>,
}

/// A link the file you asked about holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutgoingLink {
    /// The target as written, between `[[` and the `#`, `^`, `|` or `]]`
    /// after it.
    pub target: String,
    /// The heading or block after the target.
    pub fragment: Option<String>,
    /// The path of the file the link leads to, or `None` when no file
    /// matches.
    pub path: Option<String>,
    /// The name to show: the title of the file the link leads to, or the
    /// target as written.
    pub title: String,
    /// Whether the link is an embed, `![[…]]`.
    pub embed: bool,
    pub place: LinkPlace,
    /// The whole link. `None` for a link in a property.
    pub range: Option<Range<usize>>,
}

/// A Markdown file whose text names the file you asked about without
/// linking to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MentioningFile {
    pub path: String,
    /// The file's name as the file tree shows it: without `.md`.
    pub title: String,
    /// The revision of the file's bytes, which a link to the mention
    /// carries.
    pub revision: String,
    /// Its mentions, in order.
    pub mentions: Vec<UnlinkedMention>,
}

/// The files that name the file you asked about without linking to it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct MentioningFiles {
    /// The files in path order.
    pub files: Vec<MentioningFile>,
    /// Whether the search read every file that could name it. `false`
    /// when it stopped early, so other files may name it too.
    pub complete: bool,
}

/// Text that names the file you asked about: its title or an alias.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UnlinkedMention {
    pub range: Range<usize>,
    /// The text as written.
    pub text: String,
    /// The mention in its line. `None` for a file that kept changing while
    /// the report read it.
    pub snippet: Option<Snippet>,
}

impl Workspace {
    /// The Markdown files that link to the file at `path`, in path order,
    /// each with its links to it and their snippets.
    pub fn backlinks(&self, path: &str) -> Result<Vec<LinkingFile>, AppError> {
        backlinks(self.engine(), path).map_err(|error| crate::items::read_error(error, path))
    }

    /// The links the file at `path` holds, in its body in order and then
    /// in its properties by property name.
    pub fn outgoing_links(&self, path: &str) -> Result<Vec<OutgoingLink>, AppError> {
        outgoing_links(self.engine(), path).map_err(|error| crate::items::read_error(error, path))
    }

    /// The Markdown files whose bodies name the file at `path` without a
    /// link, in path order and at most
    /// [`local_core::MAX_UNLINKED_MENTION_SOURCES`] of them, each with its
    /// mentions and their snippets, and whether the search read every file
    /// that could name it.
    pub fn unlinked_mentions(&self, path: &str) -> Result<MentioningFiles, AppError> {
        unlinked_mentions(self.engine(), path)
            .map_err(|error| crate::items::read_error(error, path))
    }
}

/// [`Workspace::backlinks`], with `local-core`'s error.
pub(crate) fn backlinks(
    engine: &WorkspaceEngine,
    path: &str,
) -> Result<Vec<LinkingFile>, CoreError> {
    ensure_file(engine, path)?;
    for attempt in 1..=READ_ATTEMPTS {
        let mut changed = false;
        let mut files = Vec::new();
        for backlink in engine.backlink_details(path)? {
            let text = if backlink.mentions.iter().any(|link| link.range.is_some()) {
                let text = text_at(engine, &backlink.source, &backlink.revision);
                changed |= text.is_none();
                text
            } else {
                None
            };
            files.push(LinkingFile {
                title: title_of(&backlink.source),
                path: backlink.source,
                revision: backlink.revision,
                links: backlink
                    .mentions
                    .into_iter()
                    .map(|link| IncomingLink {
                        snippet: text
                            .as_deref()
                            .zip(link.range.clone())
                            .and_then(|(text, range)| snippet(text, range)),
                        place: link.place,
                        range: link.range,
                    })
                    .collect(),
            });
        }
        if !changed || attempt == READ_ATTEMPTS {
            return Ok(files);
        }
    }
    Ok(Vec::new())
}

/// [`Workspace::outgoing_links`], with `local-core`'s error.
pub(crate) fn outgoing_links(
    engine: &WorkspaceEngine,
    path: &str,
) -> Result<Vec<OutgoingLink>, CoreError> {
    ensure_file(engine, path)?;
    Ok(engine
        .outgoing_links(path)?
        .into_iter()
        .map(|link| OutgoingLink {
            title: link
                .resolved
                .as_deref()
                .map_or_else(|| link.target.clone(), title_of),
            target: link.target,
            fragment: link.fragment,
            path: link.resolved,
            embed: link.embed,
            place: link.place,
            range: link.range,
        })
        .collect())
}

/// [`Workspace::unlinked_mentions`], with `local-core`'s error.
pub(crate) fn unlinked_mentions(
    engine: &WorkspaceEngine,
    path: &str,
) -> Result<MentioningFiles, CoreError> {
    ensure_file(engine, path)?;
    for attempt in 1..=READ_ATTEMPTS {
        let mut changed = false;
        let mut files: Vec<MentioningFile> = Vec::new();
        let mut text = None;
        let found = engine.unlinked_mentions(path)?;
        for mention in found.mentions {
            // The engine lists each file's mentions together.
            if files.last().is_none_or(|file| file.path != mention.source) {
                text = text_at(engine, &mention.source, &mention.revision);
                changed |= text.is_none();
                files.push(MentioningFile {
                    title: title_of(&mention.source),
                    path: mention.source,
                    revision: mention.revision,
                    mentions: Vec::new(),
                });
            }
            if let Some(file) = files.last_mut() {
                file.mentions.push(UnlinkedMention {
                    snippet: text
                        .as_deref()
                        .and_then(|text| snippet(text, mention.range.clone())),
                    range: mention.range,
                    text: mention.text,
                });
            }
        }
        if !changed || attempt == READ_ATTEMPTS {
            return Ok(MentioningFiles {
                files,
                complete: found.complete,
            });
        }
    }
    Ok(MentioningFiles::default())
}

/// Fails with `file_not_found` unless a file is at `path`.
fn ensure_file(engine: &WorkspaceEngine, path: &str) -> Result<(), CoreError> {
    let file = engine.resolve_managed_path(path, OPERATION)?;
    if std::fs::symlink_metadata(&file).is_ok_and(|metadata| metadata.is_file()) {
        Ok(())
    } else {
        Err(CoreError::new(
            "file_not_found",
            ErrorCategory::Filesystem,
            "No file is at this path",
            OPERATION,
        ))
    }
}

/// The text of the Markdown file at `path`, when it still holds
/// `revision`. The engine keeps the files its link reads just read, so
/// this reads no file again.
fn text_at(engine: &WorkspaceEngine, path: &str, revision: &str) -> Option<Arc<str>> {
    engine.link_text(path, revision)
}

/// The file's name as the file tree shows it.
fn title_of(path: &str) -> String {
    shown_name(path.rsplit('/').next().unwrap_or(path), EntryKind::File)
}

/// The snippet of `text` around `range`: the range's line without its
/// list, quote or heading marker, and the rest of its paragraph when the
/// line is short, cut to about [`SNIPPET_CHARS`] characters around the
/// range. `None` when `range` doesn't fall on characters of `text`.
pub fn snippet(text: &str, range: Range<usize>) -> Option<Snippet> {
    let Range { start, end } = range;
    if start > end
        || end > text.len()
        || !text.is_char_boundary(start)
        || !text.is_char_boundary(end)
    {
        return None;
    }
    let line_start = text[..start].rfind('\n').map_or(0, |at| at + 1);
    let line_end = text[end..].find('\n').map_or(text.len(), |at| end + at);
    let line = &text[line_start..line_end];
    let (marker, kind) = block_marker(line);
    let content_start = line_start + marker.min(start - line_start);
    let mut before = text[content_start..start].trim_start().to_owned();
    let highlight = text[start..end].to_owned();
    let mut after = text[end..line_end].trim_end().to_owned();

    let mut length = chars(&before) + chars(&highlight) + chars(&after);
    if length < SHORT_LINE_CHARS {
        // The lines after it that continue its paragraph or list item.
        for next in text[line_end..].split('\n').skip(1) {
            let piece = next.trim();
            if piece.is_empty() || starts_block(next) || length + 1 + chars(piece) > SNIPPET_CHARS {
                break;
            }
            after.push(' ');
            after.push_str(piece);
            length += 1 + chars(piece);
        }
        // The lines before it in its paragraph, up to the list item or
        // quote that starts it. A heading is a paragraph of its own.
        if kind == Marker::None && !starts_block(line) {
            for previous in text[..line_start].rsplit('\n').skip(1) {
                let (marker, kind) = block_marker(previous);
                let piece = previous[marker..].trim();
                if previous.trim().is_empty()
                    || kind == Marker::Heading
                    || (kind == Marker::None && starts_block(previous))
                    || length + 1 + chars(piece) > SNIPPET_CHARS
                {
                    break;
                }
                before = format!("{piece} {before}");
                length += 1 + chars(piece);
                if kind == Marker::Item {
                    break;
                }
            }
        }
    }
    Some(window(before, highlight, after))
}

/// What starts a line of Markdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    None,
    Heading,
    /// A list item, a task or a quote.
    Item,
}

/// How many bytes of `line` its block markers take, with the spaces after
/// them, and the kind of the last one: a quote's `>`, a heading's `#`s, a
/// list item's bullet or number, and a task's box.
fn block_marker(line: &str) -> (usize, Marker) {
    let bytes = line.as_bytes();
    let spaces = |mut at: usize| {
        while matches!(bytes.get(at), Some(b' ' | b'\t')) {
            at += 1;
        }
        at
    };
    let mut at = spaces(0);
    let mut kind = Marker::None;
    while bytes.get(at) == Some(&b'>') {
        at = spaces(at + 1);
        kind = Marker::Item;
    }
    let hashes = bytes[at..].iter().take_while(|byte| **byte == b'#').count();
    if (1..=6).contains(&hashes) && matches!(bytes.get(at + hashes), None | Some(b' ' | b'\t')) {
        return (spaces(at + hashes), Marker::Heading);
    }
    let digits = bytes[at..]
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    let bullet = if matches!(bytes.get(at), Some(b'-' | b'*' | b'+')) {
        Some(at + 1)
    } else if (1..=9).contains(&digits) && matches!(bytes.get(at + digits), Some(b'.' | b')')) {
        Some(at + digits + 1)
    } else {
        None
    };
    if let Some(after) = bullet
        && matches!(bytes.get(after), Some(b' ' | b'\t'))
    {
        at = spaces(after);
        kind = Marker::Item;
        // A task's box.
        if bytes.get(at) == Some(&b'[')
            && matches!(bytes.get(at + 1), Some(b' ' | b'x' | b'X' | b'-' | b'/'))
            && bytes.get(at + 2) == Some(&b']')
            && matches!(bytes.get(at + 3), None | Some(b' ' | b'\t'))
        {
            at = spaces(at + 3);
        }
    }
    (at, kind)
}

/// Whether `line` starts a block of its own rather than continuing a
/// paragraph: a heading, a list item, a quote, a code fence, a table row,
/// a math block or a rule.
fn starts_block(line: &str) -> bool {
    let trimmed = line.trim();
    if block_marker(line).1 != Marker::None
        || ["```", "~~~", "|", "$$"]
            .iter()
            .any(|start| trimmed.starts_with(start))
    {
        return true;
    }
    let marks: Vec<char> = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    marks.len() >= 3
        && ['-', '*', '_']
            .iter()
            .any(|mark| marks.iter().all(|c| c == mark))
}

fn chars(text: &str) -> usize {
    text.chars().count()
}

/// The snippet with `before` and `after` cut so it holds about
/// [`SNIPPET_CHARS`] characters, the highlight whole.
fn window(before: String, highlight: String, after: String) -> Snippet {
    let (before_chars, after_chars) = (chars(&before), chars(&after));
    if before_chars + chars(&highlight) + after_chars <= SNIPPET_CHARS {
        return Snippet {
            before,
            highlight,
            after,
        };
    }
    let room = SNIPPET_CHARS.saturating_sub(chars(&highlight));
    let mut keep_before = room / 2;
    let mut keep_after = room - keep_before;
    if before_chars < keep_before {
        keep_after += keep_before - before_chars;
        keep_before = before_chars;
    } else if after_chars < keep_after {
        keep_before += keep_after - after_chars;
        keep_after = after_chars;
    }
    Snippet {
        before: keep_end(&before, keep_before),
        highlight,
        after: keep_start(&after, keep_after),
    }
}

/// The last `keep` characters of `text`, starting at a word when one
/// starts close by, after `…`.
fn keep_end(text: &str, keep: usize) -> String {
    let total = chars(text);
    if total <= keep {
        return text.to_owned();
    }
    let cut = text
        .char_indices()
        .nth(total - keep)
        .map_or(text.len(), |(at, _)| at);
    let mut kept = &text[cut..];
    let split_word =
        !text[..cut].ends_with(char::is_whitespace) && !kept.starts_with(char::is_whitespace);
    if split_word
        && let Some((at, space)) = kept
            .char_indices()
            .take(WORD_SLACK)
            .find(|(_, c)| c.is_whitespace())
    {
        kept = &kept[at + space.len_utf8()..];
    }
    format!("…{}", kept.trim_start())
}

/// The first `keep` characters of `text`, ending at a word when one ends
/// close by, before `…`.
fn keep_start(text: &str, keep: usize) -> String {
    if chars(text) <= keep {
        return text.to_owned();
    }
    let cut = text
        .char_indices()
        .nth(keep)
        .map_or(text.len(), |(at, _)| at);
    let mut kept = &text[..cut];
    let split_word =
        !kept.ends_with(char::is_whitespace) && !text[cut..].starts_with(char::is_whitespace);
    if split_word {
        let slack_start = kept
            .char_indices()
            .rev()
            .nth(WORD_SLACK.saturating_sub(1))
            .map_or(0, |(at, _)| at);
        if let Some(space) = kept[slack_start..].rfind(char::is_whitespace) {
            kept = &kept[..slack_start + space];
        }
    }
    format!("{}…", kept.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The snippet of the first `needle` in `text`.
    fn around(text: &str, needle: &str) -> Snippet {
        let start = text.find(needle).expect("the text holds the needle");
        snippet(text, start..start + needle.len()).expect("a snippet")
    }

    fn parts(snippet: &Snippet) -> (&str, &str, &str) {
        (&snippet.before, &snippet.highlight, &snippet.after)
    }

    #[test]
    fn a_link_in_a_short_line_shows_with_its_line() {
        let text = "# Garden\n\nPlant [[Tomatoes]] in May.\n\nNext paragraph.\n";
        assert_eq!(
            parts(&around(text, "[[Tomatoes]]")),
            ("Plant ", "[[Tomatoes]]", " in May.")
        );
    }

    #[test]
    fn a_link_at_the_start_or_end_of_the_text_needs_no_line_breaks() {
        let text = "[[Tomatoes]] first";
        assert_eq!(
            parts(&around(text, "[[Tomatoes]]")),
            ("", "[[Tomatoes]]", " first")
        );
        let text = "last [[Tomatoes]]";
        assert_eq!(
            parts(&around(text, "[[Tomatoes]]")),
            ("last ", "[[Tomatoes]]", "")
        );
        assert_eq!(parts(&around("[[A]]", "[[A]]")), ("", "[[A]]", ""));
    }

    #[test]
    fn list_quote_heading_and_task_markers_are_left_out() {
        for (line, before) in [
            ("- see [[A]]", "see "),
            ("  * see [[A]]", "see "),
            ("12. see [[A]]", "see "),
            ("> see [[A]]", "see "),
            ("> - [ ] see [[A]]", "see "),
            ("- [x] see [[A]]", "see "),
            ("## see [[A]]", "see "),
        ] {
            let text = format!("{line}\n");
            assert_eq!(around(&text, "[[A]]").before, before, "{line}");
        }
        // A link right after the marker keeps its first character.
        assert_eq!(
            parts(&around("- [[A]] now", "[[A]]")),
            ("", "[[A]]", " now")
        );
    }

    #[test]
    fn a_short_line_takes_the_rest_of_its_paragraph() {
        let text = "Intro\n\nWe planted\n[[Tomatoes]] and\nbasil today.\n\nOther\n";
        assert_eq!(
            parts(&around(text, "[[Tomatoes]]")),
            ("We planted ", "[[Tomatoes]]", " and basil today.")
        );
        // A list item takes its continuation lines, not the next item.
        let text = "- one\n- see [[A]]\n  more of it\n- three\n";
        assert_eq!(
            parts(&around(text, "[[A]]")),
            ("see ", "[[A]]", " more of it")
        );
        // A continuation line takes the item it belongs to.
        let text = "- one\n- the item\n  [[A]] here\n";
        assert_eq!(
            parts(&around(text, "[[A]]")),
            ("the item ", "[[A]]", " here")
        );
        // A heading stays out of the paragraph under it.
        let text = "# Title\n[[A]] here\n";
        assert_eq!(parts(&around(text, "[[A]]")), ("", "[[A]]", " here"));
        // So do code fences and tables.
        let text = "```\ncode\n```\n[[A]] here\n| a | b |\n";
        assert_eq!(parts(&around(text, "[[A]]")), ("", "[[A]]", " here"));
    }

    #[test]
    fn a_long_line_is_cut_around_the_link_at_words() {
        let words = "word ".repeat(60);
        let text = format!("{words}[[Tomatoes]] {words}");
        let cut = around(&text, "[[Tomatoes]]");
        assert!(cut.before.starts_with("…word"), "{:?}", cut.before);
        assert!(cut.after.ends_with("word…"), "{:?}", cut.after);
        let total = chars(&cut.before) + chars(&cut.highlight) + chars(&cut.after);
        assert!(total <= SNIPPET_CHARS + 2, "{total}");
        assert!(total >= SNIPPET_CHARS - 2 * WORD_SLACK, "{total}");
        // The room one side doesn't need goes to the other.
        let text = format!("A [[Tomatoes]] {words}");
        let cut = around(&text, "[[Tomatoes]]");
        assert_eq!(cut.before, "A ");
        assert!(chars(&cut.after) > SNIPPET_CHARS - 20);
    }

    #[test]
    fn a_long_word_is_cut_where_it_must_be() {
        let long = "x".repeat(400);
        let text = format!("{long}[[A]]{long}");
        let cut = around(&text, "[[A]]");
        assert_eq!(chars(&cut.before), (SNIPPET_CHARS - 5) / 2 + 1);
        assert!(cut.before.starts_with('…'));
        assert!(cut.after.ends_with('…'));
    }

    #[test]
    fn cuts_never_split_a_character() {
        let text = format!("{}[[Café]]{}", "é🌱 ".repeat(80), " ñ🍅".repeat(80));
        let cut = around(&text, "[[Café]]");
        assert_eq!(cut.highlight, "[[Café]]");
        assert!(cut.before.starts_with('…'));
        assert!(cut.after.ends_with('…'));
        assert!(chars(&cut.before) + chars(&cut.after) <= SNIPPET_CHARS);
    }

    #[test]
    fn a_link_longer_than_the_snippet_shows_whole() {
        let link = format!("[[{}]]", "a".repeat(300));
        let text = format!("before {link} after");
        let cut = around(&text, &link);
        assert_eq!(parts(&cut), ("…", link.as_str(), "…"));
    }

    #[test]
    fn text_with_lf_line_endings_gives_no_carriage_returns() {
        // The engine gives each CRLF as LF, so ranges and lines agree.
        let text = "---\nid: note_1\n---\nOne\nsee [[A]] here\nTwo\n";
        let cut = around(text, "[[A]]");
        assert_eq!(parts(&cut), ("One see ", "[[A]]", " here Two"));
        // A stray carriage return at a line's end doesn't show.
        let text = "see [[A]] here\r\n";
        assert_eq!(parts(&around(text, "[[A]]")), ("see ", "[[A]]", " here"));
    }

    #[test]
    fn a_range_off_the_text_gives_no_snippet() {
        assert_eq!(snippet("short", 2..9), None);
        let backwards = Range { start: 4, end: 2 };
        assert_eq!(snippet("short", backwards), None);
        // Inside a character.
        assert_eq!(snippet("é", 1..2), None);
    }
}

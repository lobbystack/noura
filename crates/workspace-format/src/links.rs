//! Links between workspace files, as ADR 0005 decides: every link is
//! `[[Title]]`, or `[[Folder/Title]]` when two files share the title, in a
//! body and in a property alike. This module finds links in text, says
//! which file a link leads to, writes the link Noura uses for a file, and
//! rewrites links after a file moves. It reads no file: callers pass the
//! workspace's file paths.
//!
//! A link leads where the editor sends it: relative to the linking file,
//! then from the top of the workspace, then by file name anywhere in the
//! workspace, ignoring case and preferring the linking file's folder and
//! then the shortest path. `Plan` finds `Plan.md`. A file attached to a
//! chat, in `Chats/<chat>/files/`, comes last, so attaching one never takes
//! over a link that names another file.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

use serde_json::Value;

use crate::chat_files::chat_of_file;

/// The workspace's file paths, ready to resolve links against.
#[derive(Debug, Clone, Default)]
pub struct LinkTargets {
    paths: HashSet<String>,
    /// Each file by its lowercase file name, extension included.
    by_name: HashMap<String, Vec<String>>,
    /// How many files show each title, by lowercase title: a Markdown
    /// file's name without `.md`, any other file's whole name.
    titles: HashMap<String, usize>,
}

impl LinkTargets {
    /// Every file in `paths`, workspace-relative with `/` between parts.
    pub fn new<'a>(paths: impl IntoIterator<Item = &'a str>) -> Self {
        let mut targets = Self::default();
        for path in paths {
            targets.insert(path);
        }
        targets
    }

    /// Add the file at `path`.
    pub fn insert(&mut self, path: &str) {
        if !self.paths.insert(path.to_owned()) {
            return;
        }
        let name = file_name(path).to_lowercase();
        self.by_name.entry(name).or_default().push(path.to_owned());
        // An attached file is linked by its path, so it shares no title.
        if chat_of_file(path).is_none() {
            *self
                .titles
                .entry(title_of(path).to_lowercase())
                .or_default() += 1;
        }
    }

    /// Whether `path` is one of the files.
    pub fn contains(&self, path: &str) -> bool {
        self.paths.contains(path)
    }

    /// The file that a link to `target`, written in the file at `source`,
    /// leads to. `target` is what stands between `[[` and `]]`, with or
    /// without a heading after `#` or a label after `|`. A `\` before the
    /// `|` belongs to the target: only a link in a table row writes `\|`
    /// before its label, and [`body_links`] leaves that `\` out.
    pub fn resolve(&self, source: &str, target: &str) -> Option<String> {
        self.resolve_among(source, target, |_| true)
    }

    /// The file a link leads to in a property that expects certain files,
    /// as a task's `project` expects a project: the first file
    /// [`resolve`](Self::resolve) would try that `fits`. An event that
    /// shares the project's title never takes the link over.
    pub fn resolve_among(
        &self,
        source: &str,
        target: &str,
        fits: impl Fn(&str) -> bool,
    ) -> Option<String> {
        let path = link_path(target);
        if path.is_empty() || has_scheme(&path) {
            return None;
        }
        let source_folder = folder_of(source);
        let direct = if path.starts_with('/') {
            vec![join_path("", &path)]
        } else {
            vec![join_path(source_folder, &path), join_path("", &path)]
        };
        for candidate in direct.into_iter().flatten() {
            if let Some(found) = variants(&candidate)
                .into_iter()
                .find(|variant| self.paths.contains(variant) && fits(variant))
            {
                return Some(found);
            }
        }
        let wanted = variants(path.trim_start_matches('/')).map(|variant| variant.to_lowercase());
        wanted
            .iter()
            .filter_map(|variant| self.by_name.get(file_name(variant)))
            .flatten()
            .filter(|file| fits(file))
            .filter(|file| {
                let lower = file.to_lowercase();
                wanted
                    .iter()
                    .any(|variant| lower == *variant || lower.ends_with(&format!("/{variant}")))
            })
            .min_by(|left, right| {
                let rank = |file: &str| {
                    (
                        chat_of_file(file).is_some(),
                        folder_of(file) != source_folder,
                    )
                };
                rank(left)
                    .cmp(&rank(right))
                    .then(left.split('/').count().cmp(&right.split('/').count()))
                    .then(left.to_lowercase().cmp(&right.to_lowercase()))
                    .then(left.cmp(right))
            })
            .cloned()
    }

    /// What Noura writes between `[[` and `]]` to link the file at `path`
    /// from the file at `source`: its title when no other file shares it,
    /// otherwise its path from the top of the workspace without `.md`.
    /// When that leads elsewhere from `source`, the path with `/` before
    /// it, then the path with its extension. A file attached to a chat
    /// always takes its whole path.
    pub fn link_for(&self, source: &str, path: &str) -> String {
        let title = title_of(path);
        let shared = self
            .titles
            .get(&title.to_lowercase())
            .is_some_and(|count| *count > 1);
        let without_md = path.strip_suffix(".md").unwrap_or(path);
        let mut links = vec![
            without_md.to_owned(),
            format!("/{without_md}"),
            path.to_owned(),
            format!("/{path}"),
        ];
        if chat_of_file(path).is_some() {
            links = vec![path.to_owned(), format!("/{path}")];
        } else if !shared {
            links.insert(0, title.to_owned());
        }
        links
            .iter()
            .find(|link| self.resolve(source, link).as_deref() == Some(path))
            .unwrap_or(&links[0])
            .clone()
    }
}

/// A link's place in a body, as byte ranges of the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyLink {
    /// The target, between `[[` and the `#`, `^`, `|` or `]]` after it,
    /// without the spaces around it. In a table row, a `\` before the `|`
    /// isn't part of it.
    pub target: Range<usize>,
    /// The whole link, from `[[`, or from the `!` of an embed, through
    /// `]]`.
    pub whole: Range<usize>,
    /// Whether the link is an embed, `![[…]]`.
    pub embed: bool,
    /// The heading or block after the target, up to `|` or `]]`, without
    /// the spaces around it: `Beds` in `[[Garden#Beds]]`, `^tip` in
    /// `[[Garden#^tip]]`. After `#`, the `#` isn't part of it. A target
    /// that ends at `^`, as in `[[Garden^tip]]`, gives `^tip`. `None` when
    /// the link names no heading or block.
    pub fragment: Option<Range<usize>>,
    /// The label after the first `|`, without the spaces around it, or
    /// `None` without one. A link in a table row, as [`in_table`] finds
    /// it, writes `\|` instead, as in `[[Garden\|garden]]`, so the `|`
    /// doesn't split the cell; there the backslash belongs to neither the
    /// target nor the fragment. Anywhere else the backslash is part of
    /// the target or the fragment before the `|`.
    pub label: Option<Range<usize>>,
}

/// The `[[…]]` and `![[…]]` links in Markdown `text`, in order. Links in
/// fenced code blocks and in inline code don't count. The text is read
/// from its first byte: pass a body, or start after the frontmatter with
/// [`crate::body_start`], or links in properties count as body links.
pub fn body_links(text: &str) -> Vec<BodyLink> {
    let mut links = Vec::new();
    let lines = prose_lines(text, 0);
    for (&(start, line), row) in lines.iter().zip(table_rows(&lines)) {
        line_links(line, start, row, &mut links);
    }
    links
}

/// Each line of `text` from byte `from` on, with the byte it starts at
/// and its line break, leaving out fenced code blocks and their fences.
fn prose_lines(text: &str, from: usize) -> Vec<(usize, &str)> {
    let mut lines = Vec::new();
    let mut fence: Option<(u8, usize)> = None;
    let mut offset = from;
    for line in text[from..].split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let trimmed = line.trim_start_matches(' ');
        let indent = line.len() - trimmed.len();
        let run = |mark: u8| trimmed.bytes().take_while(|byte| *byte == mark).count();
        if indent < 4 {
            match fence {
                Some((mark, length)) => {
                    if run(mark) >= length && trimmed[run(mark)..].trim().is_empty() {
                        fence = None;
                    }
                    continue;
                }
                None => {
                    for mark in *b"`~" {
                        if run(mark) >= 3 {
                            fence = Some((mark, run(mark)));
                        }
                    }
                    if fence.is_some() {
                        continue;
                    }
                }
            }
        } else if fence.is_some() {
            continue;
        }
        lines.push((start, line));
    }
    lines
}

/// The links on one line that starts at byte `start` of the text, which
/// is a table row when `row` is true.
fn line_links(line: &str, start: usize, row: bool, links: &mut Vec<BodyLink>) {
    let bytes = line.as_bytes();
    let mut index = 0;
    // The byte a backslash escaped last, so `\![[…]]` is no embed.
    let mut escaped = None;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => {
                escaped = Some(index + 1);
                index += 2;
            }
            b'`' => {
                let ticks = bytes[index..]
                    .iter()
                    .take_while(|byte| **byte == b'`')
                    .count();
                let closing = "`".repeat(ticks);
                match line[index + ticks..].find(&closing) {
                    Some(end) => index += ticks + end + ticks,
                    None => index += ticks,
                }
            }
            b'[' if bytes.get(index + 1) == Some(&b'[') => {
                let inner_start = index + 2;
                let Some(length) = line[inner_start..].find("]]") else {
                    return;
                };
                let inner = &line[inner_start..inner_start + length];
                if inner.contains("[[") || inner.trim().is_empty() {
                    index += 2;
                    continue;
                }
                let separator = label_separator(inner, row);
                let head = separator.map_or(inner.len(), |(at, _)| at);
                let target_length = target_end(inner, row);
                let target = &inner[..target_length];
                let leading = target.len() - target.trim_start().len();
                let trimmed = target.trim();
                let close = inner_start + length + 2;
                if !trimmed.is_empty() {
                    let from = start + inner_start + leading;
                    let embed = index > 0 && bytes[index - 1] == b'!' && escaped != Some(index - 1);
                    let open = if embed { index - 1 } else { index };
                    let fragment = match inner.as_bytes().get(target_length) {
                        Some(b'#') => Some(target_length + 1),
                        Some(b'^') => Some(target_length),
                        _ => None,
                    }
                    .and_then(|from| trimmed_range(inner, from, head));
                    let label =
                        separator.and_then(|(_, label)| trimmed_range(inner, label, inner.len()));
                    let shift = |range: Range<usize>| {
                        start + inner_start + range.start..start + inner_start + range.end
                    };
                    links.push(BodyLink {
                        target: from..from + trimmed.len(),
                        whole: start + open..start + close,
                        embed,
                        fragment: fragment.map(shift),
                        label: label.map(shift),
                    });
                }
                index = close;
            }
            _ => index += 1,
        }
    }
}

/// `text` with the target of each link that `rename` gives a new target
/// for replaced by it, or `None` when no link changes. Headings, labels
/// and everything else keep their bytes.
pub fn rewrite_body_links(
    text: &str,
    mut rename: impl FnMut(&str) -> Option<String>,
) -> Option<String> {
    rewrite_links_at(text, |_, target| rename(target))
}

/// [`rewrite_body_links`], with `rename` also taking the byte where the
/// target starts, so a link in the frontmatter can lead elsewhere than the
/// same link in the body.
pub fn rewrite_links_at(
    text: &str,
    mut rename: impl FnMut(usize, &str) -> Option<String>,
) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut changed = false;
    for link in body_links(text) {
        let target = &text[link.target.clone()];
        let Some(new) = rename(link.target.start, target) else {
            continue;
        };
        if new == target {
            continue;
        }
        out.push_str(&text[copied..link.target.start]);
        out.push_str(&new);
        copied = link.target.end;
        changed = true;
    }
    changed.then(|| {
        out.push_str(&text[copied..]);
        out
    })
}

/// Where the label separator stands in what a link holds between `[[` and
/// `]]`, with where the label starts after it: the first `|`, or in a
/// table row, when `row` is true, the `\` right before it. `None` without
/// a label.
fn label_separator(inner: &str, row: bool) -> Option<(usize, usize)> {
    let pipe = inner.find('|')?;
    let at = if row && inner[..pipe].ends_with('\\') {
        pipe - 1
    } else {
        pipe
    };
    Some((at, pipe + 1))
}

/// Where the target ends in what a link holds between `[[` and `]]`: at
/// the first `#` or `^` before the label, at the label's separator, as
/// [`label_separator`] finds it, or at the end.
fn target_end(inner: &str, row: bool) -> usize {
    let head = label_separator(inner, row).map_or(inner.len(), |(at, _)| at);
    inner[..head].find(['#', '^']).unwrap_or(head)
}

/// The target of a property value that is a link, `[[Title]]` or
/// `[[Folder/Title]]`, with a heading or a label allowed after it. Spaces
/// around the brackets don't count. Any other value is no link.
pub fn property_link(value: &str) -> Option<&str> {
    let inner = value.trim().strip_prefix("[[")?.strip_suffix("]]")?;
    if inner.contains("[[") || inner.contains("]]") {
        return None;
    }
    let target = inner[..target_end(inner, false)].trim();
    (!target.is_empty()).then_some(target)
}

/// The link Noura writes in a property or a body for `target`, such as
/// `[[Garden]]`.
pub fn link(target: &str) -> String {
    format!("[[{target}]]")
}

/// `value` with each link in it that `rename` gives a new target for
/// rewritten: a link string, or a list holding link strings. `None` when
/// nothing changes. A heading or a label after the target stays.
pub fn rewrite_property_links(
    value: &Value,
    rename: &mut impl FnMut(&str) -> Option<String>,
) -> Option<Value> {
    match value {
        Value::String(text) => {
            let target = property_link(text)?;
            let new = rename(target)?;
            if new == target {
                return None;
            }
            let at = text.find(target)?;
            Some(Value::String(format!(
                "{}{new}{}",
                &text[..at],
                &text[at + target.len()..]
            )))
        }
        Value::Array(items) => {
            let mut changed = false;
            let items = items
                .iter()
                .map(|item| match rewrite_property_links(item, rename) {
                    Some(new) => {
                        changed = true;
                        new
                    }
                    None => item.clone(),
                })
                .collect();
            changed.then_some(Value::Array(items))
        }
        _ => None,
    }
}

/// The link targets a property value holds: a link string, or each link
/// string in a list.
pub fn property_links(value: &Value) -> Vec<&str> {
    match value {
        Value::String(text) => property_link(text).into_iter().collect(),
        Value::Array(items) => items
            .iter()
            .filter_map(|item| item.as_str().and_then(property_link))
            .collect(),
        _ => Vec::new(),
    }
}

/// The lowercase file name a link target names, with `.md` added when it
/// names no extension, as the index looks links up by: `Plan` and
/// `Folder/plan.md` both give `plan.md`.
pub fn link_name(target: &str) -> String {
    let path = link_path(target);
    let name = file_name(&path);
    if has_extension(name) {
        name.to_lowercase()
    } else {
        format!("{}.md", name.to_lowercase())
    }
}

/// The lowercase file names a link to `path` could be looked up by: its
/// own name and, for `Report.pdf.md`, `report.pdf` too.
pub fn names_of(path: &str) -> Vec<String> {
    let name = file_name(path).to_lowercase();
    let mut names = vec![name.clone()];
    if let Some(stem) = name.strip_suffix(".md")
        && has_extension(stem)
    {
        names.push(stem.to_owned());
    }
    names
}

/// A link's target without its heading, its label or its block, with
/// `%20` and the like decoded and the spaces around it trimmed. The label
/// starts at the first `|`, and a `\` before it stays.
pub fn link_path(target: &str) -> String {
    let raw = target[..target_end(target, false)].trim();
    percent_decode(raw).unwrap_or_else(|| raw.to_owned())
}

/// The range of `text[from..to]` without the spaces around it, or `None`
/// when only spaces stand there.
fn trimmed_range(text: &str, from: usize, to: usize) -> Option<Range<usize>> {
    let part = &text[from..to];
    let leading = part.len() - part.trim_start().len();
    let trimmed = part.trim();
    (!trimmed.is_empty()).then(|| from + leading..from + leading + trimmed.len())
}

/// A heading in a Markdown file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// 1 for `#` through 6 for `######`. A setext heading is 1 when `=`
    /// underlines it and 2 when `-` does.
    pub level: u8,
    /// The heading's text, without its `#` marks and the spaces around it.
    pub text: String,
    /// The bytes of the heading's lines, without the last line break.
    pub range: Range<usize>,
}

/// The headings in a Markdown file's whole `text`, in order: ATX headings,
/// `## Beds`, and setext headings whose text is one line, underlined with
/// `=` or `-`. The frontmatter, which [`crate::body_start`] skips, and
/// fenced code hold no heading. Ranges are bytes of `text`, so a body
/// without frontmatter works too.
pub fn headings(text: &str) -> Vec<Heading> {
    let mut found = Vec::new();
    // The line before, when it could be the text of a setext heading.
    let mut candidate: Option<(usize, &str)> = None;
    let mut previous_end = None;
    let mut blank_before = true;
    for (start, line) in prose_lines(text, crate::body_start(text)) {
        let content = line_content(line);
        if previous_end != Some(start) {
            // The first line, or the first after fenced code.
            candidate = None;
            blank_before = true;
        }
        previous_end = Some(start + line.len());
        if let Some((level, heading)) = atx_heading(content) {
            found.push(Heading {
                level,
                text: heading.to_owned(),
                range: start..start + content.len(),
            });
            candidate = None;
            blank_before = true;
        } else if let (Some(level), Some((text_start, text_line))) =
            (setext_level(content), candidate)
        {
            found.push(Heading {
                level,
                text: text_line.trim().to_owned(),
                range: text_start..start + content.len(),
            });
            candidate = None;
            blank_before = true;
        } else if content.trim().is_empty() {
            candidate = None;
            blank_before = true;
        } else {
            candidate = (blank_before && is_paragraph_start(content)).then_some((start, content));
            blank_before = false;
        }
    }
    found
}

/// A line without its line break.
fn line_content(line: &str) -> &str {
    line.trim_end_matches(['\n', '\r'])
}

/// The level and text of an ATX heading line, `## Beds ##` giving
/// `(2, "Beds")`.
fn atx_heading(content: &str) -> Option<(u8, &str)> {
    let trimmed = content.trim_start_matches(' ');
    if content.len() - trimmed.len() > 3 {
        return None;
    }
    let hashes = trimmed.bytes().take_while(|byte| *byte == b'#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = &trimmed[hashes..];
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    let mut heading = rest.trim();
    // A closing run of `#`, alone or after a space, isn't part of the text.
    let without = heading.trim_end_matches('#');
    if without.is_empty() || without.ends_with([' ', '\t']) {
        heading = without.trim_end();
    }
    u8::try_from(hashes).ok().map(|level| (level, heading))
}

/// The level a setext underline gives: 1 for `===`, 2 for `---`.
fn setext_level(content: &str) -> Option<u8> {
    let trimmed = content.trim_start_matches(' ');
    if content.len() - trimmed.len() > 3 {
        return None;
    }
    let mark = trimmed.trim_end();
    if mark.is_empty() {
        None
    } else if mark.bytes().all(|byte| byte == b'=') {
        Some(1)
    } else if mark.bytes().all(|byte| byte == b'-') {
        Some(2)
    } else {
        None
    }
}

/// Whether `content` could open a paragraph, and so be a setext
/// heading's text: no list item, quote or indented code.
fn is_paragraph_start(content: &str) -> bool {
    let trimmed = content.trim_start_matches(' ');
    content.len() - trimmed.len() < 4
        && !trimmed.starts_with(['>', '\t'])
        && !is_list_item(trimmed)
        && setext_level(content).is_none()
}

/// Whether `content` opens a list item: `- `, `* `, `+ `, `1. ` or `1) `.
fn is_list_item(content: &str) -> bool {
    let trimmed = content.trim_start();
    if ["- ", "* ", "+ "]
        .iter()
        .any(|bullet| trimmed.starts_with(bullet))
        || matches!(trimmed, "-" | "*" | "+")
    {
        return true;
    }
    let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
    (1..=9).contains(&digits)
        && (trimmed[digits..].starts_with(". ") || trimmed[digits..].starts_with(") "))
}

/// What a link's fragment names.
enum Fragment {
    /// Headings, each under the one before: `A#B` is heading B under A.
    Heading(Vec<String>),
    /// The block with this ID, from `^id`.
    Block(String),
}

fn parse_fragment(fragment: &str) -> Option<Fragment> {
    let raw = fragment.trim();
    let decoded = percent_decode(raw).unwrap_or_else(|| raw.to_owned());
    let decoded = decoded.trim().trim_start_matches('#').trim_start();
    if let Some(id) = decoded.strip_prefix('^') {
        let id = id.trim();
        return (!id.is_empty() && id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-'))
            .then(|| Fragment::Block(id.to_owned()));
    }
    let parts: Vec<String> = decoded
        .split('#')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect();
    (!parts.is_empty()).then_some(Fragment::Heading(parts))
}

/// The bytes a link's fragment, the text after `#` such as `Beds` or
/// `^tip`, names in a Markdown file's whole `text`, or `None` when it
/// names nothing there:
///
/// - A heading's line for a heading's text. Case, the spaces around and
///   between words, and inline markup such as `**`, `` ` `` and links
///   don't count, and a `:`, `#`, `^`, `|`, `[` or `]` in the heading may
///   stand as a space. `A#B` names heading B in the section of heading
///   A. When several headings match, the first wins.
/// - A block for `^id`: the list item whose line ends with ` ^id`, or the
///   run of lines that ends with a line ending with ` ^id` or holding
///   only `^id`, from just after a blank line or a heading, or from the
///   line that starts the list item it continues. IDs are ASCII letters,
///   digits and `-`, and their case doesn't count.
///
/// The fragment may be percent-encoded, as in `Next%20steps`. The
/// frontmatter and fenced code hold no heading and no block.
pub fn fragment_range(text: &str, fragment: &str) -> Option<Range<usize>> {
    fragment_range_among(text, &headings(text), fragment)
}

/// [`fragment_range`] with the [`headings`] of `text` found already, to
/// look up several fragments of one text.
pub fn fragment_range_among(
    text: &str,
    headings: &[Heading],
    fragment: &str,
) -> Option<Range<usize>> {
    match parse_fragment(fragment)? {
        Fragment::Block(id) => block_range(text, &id),
        Fragment::Heading(parts) => {
            let at = heading_at(headings, 0, headings.len(), &parts)?;
            Some(headings[at].range.clone())
        }
    }
}

/// The bytes an embed of `fragment` shows from a Markdown file's whole
/// `text`, as in `![[Garden#Beds]]`: for a heading, from its line to just
/// before the next heading of the same or a higher level, or to the end;
/// for a block, the block. The fragment names what
/// [`fragment_range`] says.
pub fn section_range(text: &str, fragment: &str) -> Option<Range<usize>> {
    match parse_fragment(fragment)? {
        Fragment::Block(id) => block_range(text, &id),
        Fragment::Heading(parts) => {
            let found = headings(text);
            let at = heading_at(&found, 0, found.len(), &parts)?;
            let end = found[at + 1..]
                .iter()
                .find(|next| next.level <= found[at].level)
                .map_or(text.len(), |next| next.range.start);
            Some(found[at].range.start..end)
        }
    }
}

/// The index of the first heading among `headings[from..to]` that `parts`
/// names, each part in the section of the one before.
fn heading_at(headings: &[Heading], from: usize, to: usize, parts: &[String]) -> Option<usize> {
    let (first, rest) = parts.split_first()?;
    for at in from..to {
        if !heading_matches(&headings[at].text, first) {
            continue;
        }
        if rest.is_empty() {
            return Some(at);
        }
        let end = headings[at + 1..to]
            .iter()
            .position(|next| next.level <= headings[at].level)
            .map_or(to, |offset| at + 1 + offset);
        if let Some(found) = heading_at(headings, at + 1, end, rest) {
            return Some(found);
        }
    }
    None
}

fn heading_matches(heading: &str, wanted: &str) -> bool {
    let wanted = [heading_key(wanted), heading_key(&link_safe(wanted))];
    let plain = plain_heading(heading);
    [
        heading_key(heading),
        heading_key(&plain),
        heading_key(&link_safe(&plain)),
    ]
    .iter()
    .any(|key| !key.is_empty() && wanted.contains(key))
}

/// `text` in lowercase with each run of spaces as one space and none
/// around it.
fn heading_key(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// `text` with the characters a link can't hold after `#` as spaces.
fn link_safe(text: &str) -> String {
    text.replace(['#', '^', '|', '[', ']', ':'], " ")
}

/// A heading's text without inline markup: emphasis marks, code ticks,
/// highlights and strikethrough, and links as the text they show.
fn plain_heading(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(ch) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("[[")
            && let Some(end) = after.find("]]")
        {
            let inner = &after[..end];
            let shown = inner.split_once('|').map_or(inner, |(_, label)| label);
            plain.push_str(shown);
            rest = &after[end + 2..];
            continue;
        }
        let opening = rest.strip_prefix("![").or_else(|| rest.strip_prefix('['));
        if let Some(after) = opening
            && let Some(close) = after.find("](")
            && let Some(end) = after[close + 2..].find(')')
        {
            plain.push_str(&after[..close]);
            rest = &after[close + 2 + end + 1..];
            continue;
        }
        if !matches!(ch, '*' | '_' | '`' | '~' | '=') {
            plain.push(ch);
        }
        rest = &rest[ch.len_utf8()..];
    }
    plain
}

/// Whether the byte at `offset` of a Markdown file's whole `text` stands on
/// a line of a GFM table: its header row, its delimiter row such as
/// `|---|:-:|`, or a row after them up to a blank line, a heading, a quote
/// or a list item. A delimiter row holds at least one `|` and as many
/// cells as the header row. The frontmatter and fenced code hold no
/// table. A link with a label in a table row writes `\|` before the label,
/// as in `[[Garden\|garden]]`, so the `|` doesn't split the cell.
pub fn in_table(text: &str, offset: usize) -> bool {
    let lines = prose_lines(text, crate::body_start(text));
    lines
        .iter()
        .position(|&(start, line)| start <= offset && offset <= start + line_content(line).len())
        .is_some_and(|at| table_rows(&lines)[at])
}

/// Whether each of `lines`, as [`prose_lines`] gives them, is a table row
/// as [`in_table`] describes it, in one pass.
fn table_rows(lines: &[(usize, &str)]) -> Vec<bool> {
    let content = |index: usize| line_content(lines[index].1);
    let filled = |index: usize| !content(index).trim().is_empty();
    // Whether the line `index` follows the one before it in the same run
    // of filled lines, with no fence between.
    let continues = |index: usize| {
        index > 0
            && filled(index)
            && lines[index - 1].0 + lines[index - 1].1.len() == lines[index].0
    };
    let mut rows = vec![false; lines.len()];
    let mut index = 0;
    while index < lines.len() {
        let opens = index + 1 < lines.len()
            && filled(index)
            && continues(index + 1)
            && is_table_start(content(index), content(index + 1));
        if !opens {
            index += 1;
            continue;
        }
        rows[index] = true;
        rows[index + 1] = true;
        index += 2;
        while index < lines.len() && continues(index) {
            let line = content(index);
            if atx_heading(line).is_some()
                || line.trim_start().starts_with('>')
                || is_list_item(line)
            {
                // The line that ends the table can't be the next one's
                // header.
                index += 1;
                break;
            }
            rows[index] = true;
            index += 1;
        }
    }
    rows
}

/// Whether `header` and `delimiter`, one after the other, open a GFM table.
fn is_table_start(header: &str, delimiter: &str) -> bool {
    let trimmed = delimiter.trim_start_matches(' ');
    if delimiter.len() - trimmed.len() > 3 || !trimmed.contains('|') {
        return false;
    }
    let cells = table_cells(trimmed);
    cells.iter().all(|cell| {
        let dashes = cell.trim().trim_start_matches(':').trim_end_matches(':');
        !dashes.is_empty() && dashes.bytes().all(|byte| byte == b'-')
    }) && table_cells(header).len() == cells.len()
}

/// The cells of a table row: the text between its `|` marks, without a
/// `|` at its start or its end. An escaped `\|` splits no cell.
fn table_cells(row: &str) -> Vec<&str> {
    let mut row = row.trim();
    row = row.strip_prefix('|').unwrap_or(row);
    if row.ends_with('|') && !row.ends_with("\\|") {
        row = &row[..row.len() - 1];
    }
    let bytes = row.as_bytes();
    let mut cells = Vec::new();
    let mut from = 0;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'|' => {
                cells.push(&row[from..index]);
                index += 1;
                from = index;
            }
            _ => index += 1,
        }
    }
    cells.push(&row[from..]);
    cells
}

/// The block with the ID `id` in a Markdown file's whole `text`, as
/// [`fragment_range`] describes it.
fn block_range(text: &str, id: &str) -> Option<Range<usize>> {
    let lines = prose_lines(text, crate::body_start(text));
    for (position, &(start, line)) in lines.iter().enumerate() {
        let content = line_content(line);
        let Some(head) = before_block_id(content, id) else {
            continue;
        };
        let end = start + content.trim_end().len();
        if is_list_item(head) {
            return Some(start..end);
        }
        let mut first = start;
        for &(before_start, before) in lines[..position].iter().rev() {
            let before_content = line_content(before);
            if before_start + before.len() != first
                || before_content.trim().is_empty()
                || atx_heading(before_content).is_some()
            {
                break;
            }
            first = before_start;
            // The block is the list item that holds the ID, without the
            // items before it.
            if is_list_item(before_content) {
                break;
            }
        }
        return Some(first..end);
    }
    None
}

/// The text of a line before ` ^id` at its end, or `""` for a line that
/// holds only `^id`. `None` when the line doesn't end with that ID.
fn before_block_id<'a>(content: &'a str, id: &str) -> Option<&'a str> {
    let trimmed = content.trim_end();
    let caret = trimmed.rfind('^')?;
    if !trimmed[caret + 1..].eq_ignore_ascii_case(id) {
        return None;
    }
    let head = &trimmed[..caret];
    (head.trim().is_empty() || head.ends_with([' ', '\t'])).then_some(head)
}

/// The names a file's `aliases` property gives it: a string, or each
/// string in a list, without the spaces around it. Empty names and a
/// name that repeats another, ignoring case, are left out. Aliases don't
/// change where a link leads: a link to an alias writes the file's own
/// link with the alias as its label, `[[Garden|Backyard]]`.
pub fn aliases(properties: &BTreeMap<String, Value>) -> Vec<String> {
    let values: Vec<&str> = match properties.get("aliases") {
        Some(Value::String(alias)) => vec![alias],
        Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    let mut seen = HashSet::new();
    values
        .into_iter()
        .map(str::trim)
        .filter(|alias| !alias.is_empty() && seen.insert(alias.to_lowercase()))
        .map(str::to_owned)
        .collect()
}

/// Where a Markdown file's whole `text` mentions one of `names`, such as
/// a file's title and its aliases, without linking it, in order. A
/// mention matches a name ignoring case, as a whole word: no letter or
/// digit stands right before or after it. Text in the frontmatter, in
/// fenced and inline code, in `[[…]]` links, in `[text](url)` links and
/// images, in bare URLs, in tags such as `#garden` and in HTML tags
/// holds no mention. Where two mentions overlap, the longer one counts.
pub fn mention_ranges(text: &str, names: &[&str]) -> Vec<Range<usize>> {
    let mut wanted: Vec<&str> = Vec::new();
    for name in names.iter().map(|name| name.trim()) {
        if !name.is_empty()
            && !wanted
                .iter()
                .any(|known| known.to_lowercase() == name.to_lowercase())
        {
            wanted.push(name);
        }
    }
    if wanted.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for (start, line) in prose_lines(text, crate::body_start(text)) {
        let content = line_content(line);
        for segment in plain_segments(content) {
            let segment = start + segment.start..start + segment.end;
            find_names(text, segment, &wanted, &mut found);
        }
    }
    // The longest first, then the earliest; each keeps its place unless
    // one already kept overlaps it.
    found.sort_by(|left: &Range<usize>, right| {
        right
            .len()
            .cmp(&left.len())
            .then(left.start.cmp(&right.start))
    });
    let mut kept: Vec<Range<usize>> = Vec::new();
    for range in found {
        if kept
            .iter()
            .all(|other| range.end <= other.start || other.end <= range.start)
        {
            kept.push(range);
        }
    }
    kept.sort_by_key(|range| range.start);
    kept
}

/// The parts of one line that are plain text: not code, a link, a URL,
/// a tag or an HTML tag.
fn plain_segments(line: &str) -> Vec<Range<usize>> {
    let bytes = line.as_bytes();
    let mut segments = Vec::new();
    let mut plain_from = 0;
    let mut index = 0;
    let skip = |segments: &mut Vec<Range<usize>>, from: usize, to: usize, plain: &mut usize| {
        if *plain < from {
            segments.push(*plain..from);
        }
        *plain = to;
    };
    while index < bytes.len() {
        if !line.is_char_boundary(index) {
            index += 1;
            continue;
        }
        let before = line[..index].chars().next_back();
        let word_start = before.is_none_or(|ch| !ch.is_alphanumeric());
        match bytes[index] {
            b'\\' if line[index + 1..].starts_with("[[") => {
                let end = line[index + 3..]
                    .find("]]")
                    .map_or(line.len(), |end| index + 3 + end + 2);
                skip(&mut segments, index, end, &mut plain_from);
                index = end;
            }
            b'\\' => index += 2,
            b'`' => {
                let ticks = bytes[index..]
                    .iter()
                    .take_while(|byte| **byte == b'`')
                    .count();
                match line[index + ticks..].find(&"`".repeat(ticks)) {
                    Some(end) => {
                        let end = index + ticks + end + ticks;
                        skip(&mut segments, index, end, &mut plain_from);
                        index = end;
                    }
                    None => index += ticks,
                }
            }
            b'[' if bytes.get(index + 1) == Some(&b'[') => match line[index + 2..].find("]]") {
                Some(end) => {
                    let end = index + 2 + end + 2;
                    skip(&mut segments, index, end, &mut plain_from);
                    index = end;
                }
                None => index += 2,
            },
            b'[' => {
                let link_end = line[index + 1..].find(']').and_then(|close| {
                    let target = index + 1 + close + 1;
                    line[target..].strip_prefix('(')?;
                    line[target..].find(')').map(|end| target + end + 1)
                });
                match link_end {
                    Some(end) => {
                        skip(&mut segments, index, end, &mut plain_from);
                        index = end;
                    }
                    None => index += 1,
                }
            }
            b'#' if before.is_none_or(char::is_whitespace)
                && line[index + 1..]
                    .chars()
                    .next()
                    .is_some_and(|ch| !ch.is_whitespace() && ch != '#') =>
            {
                let end = word_end(line, index);
                skip(&mut segments, index, end, &mut plain_from);
                index = end;
            }
            b'<' if line[index + 1..]
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '/' || ch == '!') =>
            {
                match line[index..].find('>') {
                    Some(end) => {
                        let end = index + end + 1;
                        skip(&mut segments, index, end, &mut plain_from);
                        index = end;
                    }
                    None => index += 1,
                }
            }
            byte if byte.is_ascii_alphabetic() && word_start && starts_url(&line[index..]) => {
                let end = word_end(line, index);
                skip(&mut segments, index, end, &mut plain_from);
                index = end;
            }
            _ => index += 1,
        }
    }
    let end = line.len();
    if plain_from < end {
        segments.push(plain_from..end);
    }
    segments
}

/// Where the run of characters other than whitespace from `from` ends.
fn word_end(line: &str, from: usize) -> usize {
    line[from..]
        .find(char::is_whitespace)
        .map_or(line.len(), |end| from + end)
}

/// Whether `text` starts with a URL: a scheme and `://`, or `www.`.
fn starts_url(text: &str) -> bool {
    if text
        .as_bytes()
        .get(..4)
        .is_some_and(|start| start.eq_ignore_ascii_case(b"www."))
    {
        return true;
    }
    let scheme = text
        .bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'.' | b'-'))
        .count();
    scheme > 0 && text[scheme..].starts_with("://")
}

/// Each whole-word match of a name in `text[segment]`, ignoring case.
fn find_names(text: &str, segment: Range<usize>, names: &[&str], found: &mut Vec<Range<usize>>) {
    let part = &text[segment.clone()];
    for (offset, _) in part.char_indices() {
        let at = segment.start + offset;
        if text[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
        {
            continue;
        }
        for name in names {
            let Some(length) = match_length(&text[at..segment.end], name) else {
                continue;
            };
            let end = at + length;
            if !text[end..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric)
            {
                found.push(at..end);
            }
        }
    }
}

/// How many bytes at the start of `text` spell `name`, ignoring case.
fn match_length(text: &str, name: &str) -> Option<usize> {
    let mut chars = text.char_indices();
    for wanted in name.chars() {
        let (_, ch) = chars.next()?;
        if ch != wanted && !ch.to_lowercase().eq(wanted.to_lowercase()) {
            return None;
        }
    }
    Some(chars.next().map_or(text.len(), |(at, _)| at))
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

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The title a link names the file at `path` by, as in `[[Plan]]`: a
/// Markdown file's name without `.md`, any other file's whole name, as in
/// `Report.pdf`.
pub fn link_title(path: &str) -> &str {
    title_of(path)
}

/// A file's title as links name it: a Markdown file's name without `.md`,
/// any other file's whole name.
fn title_of(path: &str) -> &str {
    let name = file_name(path);
    name.strip_suffix(".md").unwrap_or(name)
}

fn folder_of(path: &str) -> &str {
    path.rfind('/').map_or("", |cut| &path[..cut])
}

/// `path` joined onto `folder` with `.` and `..` resolved, or `None` when
/// it leaves the workspace.
fn join_path(folder: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            segment => parts.push(segment),
        }
    }
    Some(parts.join("/"))
}

/// Whether the last part of `path` has an extension of up to 8 letters
/// and digits.
fn has_extension(path: &str) -> bool {
    let name = file_name(path);
    name.rfind('.').is_some_and(|dot| {
        let extension = &name[dot + 1..];
        (1..=8).contains(&extension.len()) && extension.chars().all(|ch| ch.is_ascii_alphanumeric())
    })
}

fn has_scheme(path: &str) -> bool {
    let Some(colon) = path.find(':') else {
        return false;
    };
    if !path[colon..].starts_with("://") {
        return false;
    }
    let scheme = &path[..colon];
    scheme
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '.' | '-'))
}

fn variants(candidate: &str) -> [String; 2] {
    let with_md = format!("{candidate}.md");
    if has_extension(candidate) {
        [candidate.to_owned(), with_md]
    } else {
        [with_md, candidate.to_owned()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets(text: &str) -> Vec<&str> {
        body_links(text)
            .into_iter()
            .map(|link| &text[link.target])
            .collect()
    }

    #[test]
    fn bodies_link_by_title_outside_code() {
        let text = "See [[Garden]] and ![[Plan#Steps|the plan]].\n\
                    `[[Not a link]]` and \\[[escaped]]\n\
                    ```\n[[In a fence]]\n```\n\
                    [[ Spaced ]] [[]] [[a [[b]]\n";
        assert_eq!(targets(text), ["Garden", "Plan", "Spaced", "b"]);
    }

    #[test]
    fn rewriting_keeps_headings_labels_and_every_other_byte() {
        let text = "[[Garden]], [[garden#Beds|beds]] and [[Kitchen]]\r\n";
        let rewritten = rewrite_body_links(text, |target| {
            target
                .eq_ignore_ascii_case("garden")
                .then(|| "Backyard".to_owned())
        });
        assert_eq!(
            rewritten.as_deref(),
            Some("[[Backyard]], [[Backyard#Beds|beds]] and [[Kitchen]]\r\n")
        );
        assert_eq!(rewrite_body_links(text, |_| None), None);
    }

    #[test]
    fn an_escaped_pipe_separates_the_label_in_a_table_row_only() {
        let text = "| [[Garden\\|garden]] | [[Plan#Steps\\|steps]] |\n|---|---|\n\n\
                    See [[Garden\\|garden]] and [[Plan#Steps\\|steps]].\n";
        let found = body_links(text);
        let parts: Vec<_> = found
            .iter()
            .map(|link| {
                (
                    &text[link.target.clone()],
                    link.fragment.clone().map(|range| &text[range]),
                    link.label.clone().map(|range| &text[range]),
                )
            })
            .collect();
        assert_eq!(
            parts,
            [
                ("Garden", None, Some("garden")),
                ("Plan", Some("Steps"), Some("steps")),
                ("Garden\\", None, Some("garden")),
                ("Plan", Some("Steps\\"), Some("steps")),
            ]
        );
        // Without a table row around it, the `\` stays before the `|`.
        assert_eq!(property_link("[[Garden\\|G]]"), Some("Garden\\"));
        assert_eq!(link_path("Garden\\|garden"), "Garden\\");
        assert_eq!(link_name("Plan#Steps\\|steps"), "plan.md");
        let targets = LinkTargets::new(["Garden.md"]);
        assert_eq!(targets.resolve("x.md", "Garden\\|garden"), None);
        assert_eq!(
            targets.resolve("x.md", "Garden|garden").as_deref(),
            Some("Garden.md")
        );
    }

    #[test]
    fn table_rows_are_the_header_the_delimiter_and_the_rows_after_them() {
        let text = "Intro\n| Name | Note |\n| --- | :-: |\n| a | garden |\nrow without pipes\n\n\
                    After the table.\n- item\n\n| one |\n|---|\n> quote\n\n\
                    a | b\n--- | --- | ---\n\n```\n| x |\n|---|\n```\n";
        let on = |needle: &str| in_table(text, text.find(needle).unwrap());
        assert!(!on("Intro"));
        assert!(on("| Name"));
        assert!(on(":-:"));
        assert!(on("garden"));
        assert!(on("row without pipes"));
        assert!(!on("After the table"));
        assert!(!on("- item"));
        assert!(on("| one |"));
        assert!(!on("> quote"));
        // A delimiter row with more cells than the header opens no table.
        assert!(!on("a | b"));
        // Nor does one in fenced code.
        assert!(!on("| x |"));
        // The end of the last line counts, but the frontmatter holds none.
        assert!(in_table("| a |\n|---|\n| b |", 17));
        assert!(!in_table("---\nx: |\n---\n", 5));
        assert!(!in_table("| a |\n|---|\n", 400));
    }

    #[test]
    fn a_block_in_a_list_item_starts_at_the_item() {
        let text = "- one\n- two\n  more ^id\n";
        assert_eq!(
            block_range(text, "id").map(|range| &text[range]),
            Some("- two\n  more ^id")
        );
    }

    #[test]
    fn properties_hold_links_alone_or_in_lists() {
        assert_eq!(property_link("[[Garden]]"), Some("Garden"));
        assert_eq!(
            property_link(" [[Projects/Garden|G]] "),
            Some("Projects/Garden")
        );
        assert_eq!(property_link("Garden"), None);
        assert_eq!(property_link("[[]]"), None);
        assert_eq!(property_link("[[a]] and [[b]]"), None);
        let list = serde_json::json!(["[[One]]", "[[Two]]", 3]);
        assert_eq!(property_links(&list), ["One", "Two"]);
        let renamed = rewrite_property_links(&list, &mut |target| {
            (target == "Two").then(|| "Deux".to_owned())
        });
        assert_eq!(renamed, Some(serde_json::json!(["[[One]]", "[[Deux]]", 3])));
    }

    #[test]
    fn links_resolve_as_the_editor_resolves_them() {
        let targets = LinkTargets::new([
            "Garden.md",
            "Projects/Garden/Garden.md",
            "Notes/Plan.md",
            "Report.pdf",
        ]);
        assert_eq!(
            targets.resolve("Notes/x.md", "garden").as_deref(),
            Some("Garden.md")
        );
        assert_eq!(
            targets
                .resolve("Projects/Garden/Notes.md", "Garden")
                .as_deref(),
            Some("Projects/Garden/Garden.md")
        );
        assert_eq!(
            targets.resolve("x.md", "Projects/Garden/Garden").as_deref(),
            Some("Projects/Garden/Garden.md")
        );
        assert_eq!(
            targets.resolve("x.md", "Plan").as_deref(),
            Some("Notes/Plan.md")
        );
        assert_eq!(
            targets.resolve("x.md", "Report.pdf").as_deref(),
            Some("Report.pdf")
        );
        assert_eq!(targets.resolve("x.md", "https://example.com"), None);
        assert_eq!(targets.resolve("x.md", "Missing"), None);
    }

    #[test]
    fn noura_links_by_title_and_by_path_when_two_files_share_it() {
        let targets = LinkTargets::new(["Garden.md", "Projects/Garden/Garden.md", "Notes/Plan.md"]);
        assert_eq!(targets.link_for("x.md", "Notes/Plan.md"), "Plan");
        assert_eq!(
            targets.link_for("x.md", "Projects/Garden/Garden.md"),
            "Projects/Garden/Garden"
        );
        assert_eq!(targets.link_for("x.md", "Garden.md"), "Garden");
    }

    #[test]
    fn links_behave_as_the_shared_fixtures_say() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../docs/workspace-format/fixtures/conformance-v1.json"
        ))
        .unwrap();
        let links = &fixture["links"];
        let files: Vec<&str> = links["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|file| file.as_str().unwrap())
            .collect();
        let targets = LinkTargets::new(files);
        let text = |case: &Value, key: &str| case[key].as_str().unwrap().to_owned();
        for case in links["resolve"].as_array().unwrap() {
            assert_eq!(
                targets.resolve(&text(case, "source"), &text(case, "target")),
                case["path"].as_str().map(str::to_owned),
                "{}",
                case["name"]
            );
        }
        for case in links["resolve_typed"].as_array().unwrap() {
            let of_type = &links["types"][text(case, "type")];
            assert_eq!(
                targets.resolve_among(&text(case, "source"), &text(case, "target"), |path| {
                    of_type.as_array().unwrap().contains(&path.into())
                }),
                case["path"].as_str().map(str::to_owned),
                "{}",
                case["name"]
            );
        }
        for case in links["link_for"].as_array().unwrap() {
            assert_eq!(
                link(&targets.link_for(&text(case, "source"), &text(case, "path"))),
                text(case, "link"),
                "{}",
                case["name"]
            );
        }
        for case in links["body_links"].as_array().unwrap() {
            let body = text(case, "body");
            let found: Vec<Value> = body_links(&body)
                .into_iter()
                .map(|link| Value::String(body[link.target].to_owned()))
                .collect();
            assert_eq!(Value::Array(found), case["targets"], "{}", case["name"]);
        }
        for case in links["rewrites"].as_array().unwrap() {
            let from = text(case, "from");
            let rewritten = rewrite_body_links(&text(case, "body"), |target| {
                target.eq_ignore_ascii_case(&from).then(|| text(case, "to"))
            });
            assert_eq!(rewritten, Some(text(case, "expected")), "{}", case["name"]);
        }
        let part = |body: &str, range: Option<Range<usize>>| {
            range.map_or(Value::Null, |range| Value::String(body[range].to_owned()))
        };
        for case in links["body_link_parts"].as_array().unwrap() {
            let body = text(case, "body");
            let found: Vec<Value> = body_links(&body)
                .into_iter()
                .map(|link| {
                    serde_json::json!({
                        "whole": &body[link.whole.clone()],
                        "target": &body[link.target.clone()],
                        "fragment": part(&body, link.fragment.clone()),
                        "label": part(&body, link.label.clone()),
                        "embed": link.embed,
                    })
                })
                .collect();
            assert_eq!(Value::Array(found), case["links"], "{}", case["name"]);
        }
        // A found range as the fixtures write it: its text and where it
        // starts.
        let found = |body: &str, range: Option<Range<usize>>| match range {
            Some(range) => serde_json::json!({
                "found": &body[range.clone()],
                "at": range.start,
            }),
            None => serde_json::json!({ "found": null }),
        };
        let expected = |case: &Value| {
            let mut wanted = serde_json::Map::new();
            wanted.insert("found".into(), case["found"].clone());
            if let Some(at) = case.get("at") {
                wanted.insert("at".into(), at.clone());
            }
            Value::Object(wanted)
        };
        for case in links["fragments"].as_array().unwrap() {
            let body = text(case, "text");
            let range = fragment_range(&body, &text(case, "fragment"));
            assert_eq!(found(&body, range), expected(case), "{}", case["name"]);
        }
        for case in links["sections"].as_array().unwrap() {
            let body = text(case, "text");
            let range = section_range(&body, &text(case, "fragment"));
            assert_eq!(found(&body, range), expected(case), "{}", case["name"]);
        }
        for case in links["aliases"].as_array().unwrap() {
            let properties: BTreeMap<String, Value> =
                serde_json::from_value(case["properties"].clone()).unwrap();
            assert_eq!(
                serde_json::json!(aliases(&properties)),
                case["aliases"],
                "{}",
                case["name"]
            );
        }
        for case in links["mentions"].as_array().unwrap() {
            let body = text(case, "text");
            let names: Vec<String> = serde_json::from_value(case["names"].clone()).unwrap();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let found: Vec<Value> = mention_ranges(&body, &names)
                .into_iter()
                .map(|range| found(&body, Some(range)))
                .collect();
            assert_eq!(Value::Array(found), case["mentions"], "{}", case["name"]);
        }
        for case in links["table_rows"].as_array().unwrap() {
            let body = text(case, "text");
            let mut start = 0;
            let rows: Vec<Value> = body
                .split_inclusive('\n')
                .map(|line| {
                    let row = in_table(&body, start);
                    start += line.len();
                    Value::Bool(row)
                })
                .collect();
            assert_eq!(Value::Array(rows), case["rows"], "{}", case["name"]);
        }
    }

    #[test]
    fn headings_list_levels_and_text_and_skip_the_frontmatter() {
        let text = "---\ntitle: x\n---\n# One #\nText\n\nTwo\n---\n```\n## Not\n```\n###### Six\n####### Seven\n";
        let found = headings(text);
        let found: Vec<(u8, &str, &str)> = found
            .iter()
            .map(|heading| {
                (
                    heading.level,
                    heading.text.as_str(),
                    &text[heading.range.clone()],
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                (1, "One", "# One #"),
                (2, "Two", "Two\n---"),
                (6, "Six", "###### Six"),
            ]
        );
        // A paragraph of two lines makes no setext heading of its last.
        assert!(headings("One\nTwo\n===\n").is_empty());
    }

    #[test]
    fn mentions_survive_any_text_without_splitting_characters() {
        let text = "é\\é `é` [é](é) #é <é> ü https://é é";
        assert_eq!(
            mention_ranges(text, &["é"])
                .into_iter()
                .map(|range| &text[range])
                .collect::<Vec<_>>(),
            ["é", "é", "é", "é"]
        );
        assert!(mention_ranges("Garden", &["", "  "]).is_empty());
    }

    #[test]
    fn the_body_starts_after_the_frontmatter_and_a_byte_order_mark() {
        assert_eq!(crate::body_start("---\na: 1\n---\nBody"), 13);
        assert_eq!(crate::body_start("\u{feff}---\na: 1\n---\nBody"), 3 + 13);
        assert_eq!(crate::body_start("---\n---\nBody"), 0);
        assert_eq!(crate::body_start("---\n\n---\nBody"), 9);
        assert_eq!(crate::body_start("---\na: 1\n---"), 0);
        assert_eq!(crate::body_start("Body"), 0);
    }

    #[test]
    fn the_body_starts_where_parsing_the_file_finds_it() {
        // Each file as it is on disk, and whether its frontmatter closes.
        for (bytes, closes) in [
            (&b"---\na: 1\n---\nBody\n"[..], true),
            (b"\xef\xbb\xbf---\r\na: 1\r\n---\r\nBody\r\n", true),
            // The closing line ends `\r\r\n`: the text keeps one `\r`.
            (b"---\r\na: 1\r\n---\r\r\nBody\r\n", false),
            (b"---\na: 1\n---\r\r\nBody\n", false),
        ] {
            let (text, _) = crate::raw_text::split_raw_bytes(bytes).unwrap();
            let parsed = crate::parse_markdown("Note.md", bytes);
            let body = match &parsed {
                crate::ParsedMarkdown::Unmanaged { body, .. }
                | crate::ParsedMarkdown::Malformed { body, .. } => body.clone(),
                crate::ParsedMarkdown::Managed(object) => object.body.clone(),
            };
            let start = crate::body_start(&text);
            assert_eq!(start != 0, closes, "{text:?}");
            assert_eq!(
                matches!(
                    parsed,
                    crate::ParsedMarkdown::Unmanaged {
                        frontmatter: Some(_),
                        ..
                    }
                ),
                closes,
                "{text:?}"
            );
            if closes {
                assert_eq!(text[start..], body, "{text:?}");
            }
        }
    }

    #[test]
    fn joining_never_climbs_out_of_the_workspace() {
        assert_eq!(join_path("a/b", "../c").as_deref(), Some("a/c"));
        assert_eq!(join_path("a", "../../c"), None);
        assert_eq!(join_path("", "./x/./y").as_deref(), Some("x/y"));
    }

    #[test]
    fn extensions_are_short_letters_and_digits() {
        assert!(has_extension("a/diagram.png"));
        assert!(has_extension("x.markdown"));
        assert!(!has_extension("v1.2 notes"));
        assert!(!has_extension("folder.d/Plan"));
    }

    #[test]
    fn link_names_are_the_file_names_the_index_looks_up() {
        assert_eq!(link_name("Plan"), "plan.md");
        assert_eq!(link_name("Folder/Plan.md#Top"), "plan.md");
        assert_eq!(link_name("Report.pdf"), "report.pdf");
        assert_eq!(names_of("Notes/Plan.md"), ["plan.md"]);
        assert_eq!(names_of("Report.pdf.md"), ["report.pdf.md", "report.pdf"]);
    }
}

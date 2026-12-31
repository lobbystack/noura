//! Links in the note and the lookups that resolve them through the
//! embedding app's [`LinkResolver`](crate::resolvers::LinkResolver).

use comrak::Arena;
use comrak::nodes::{AstNode, NodeValue};

use crate::bounds::RangesExt as _;
use crate::doc::MdDoc;
use crate::offset_types::{Grapheme, RangeExt as _};
use crate::operation_types::Operation;
use crate::resolvers::{LinkState, ResolvedLink};
use crate::spans::SpanKind;

/// What Return does when the caret stands in a Markdown link or image.
pub(crate) enum LinkNewline {
    /// The link or image has an address: move past its closing `)`.
    Exit(Grapheme),
    /// The link has no address (empty or whitespace-only): unwrap it to its
    /// label and place the caret at the end of that label.
    Unwrap {
        range: (Grapheme, Grapheme),
        label: String,
        caret: Grapheme,
    },
}

/// How far before the caret the `[[` of a link being typed may start, in
/// graphemes.
const LINK_QUERY_REACH: usize = 200;

/// The `[[` link being typed at the caret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkQuery {
    /// What follows `[[` up to the caret: a target, or a target, `#` and
    /// the start of a heading, as in `Plan#Go`. In a table cell, it leaves
    /// out the `\` of a `\|` that the caret splits.
    pub typed: String,
    /// Where `typed` sits: from just after `[[` to the caret.
    pub range: (Grapheme, Grapheme),
}

/// Whether `grapheme` ends what a `[[` link query may hold: a
/// `|display text`, a bracket or a new line.
fn ends_link_query(grapheme: &str) -> bool {
    matches!(grapheme, "[" | "]" | "|" | "\n" | "\r" | "\r\n")
}

/// Whether `grapheme`, after the caret, ends the part of a `[[` link
/// that a pick may replace: what [`ends_link_query`] ends, a backtick or
/// `*` that may open code or emphasis the `]]` belongs to, and in a
/// target, a `#heading`. Windows and Obsidian allow no `*` in a file name.
fn ends_closed_link_target(grapheme: &str, in_heading: bool) -> bool {
    ends_link_query(grapheme) || matches!(grapheme, "`" | "*") || (!in_heading && grapheme == "#")
}

pub fn node_link_url(node: &AstNode<'_>) -> String {
    match &node.data.borrow().value {
        NodeValue::Link(link) | NodeValue::Image(link) => link.url.clone(),
        _ => String::new(),
    }
}

/// A wikilink's target as the workspace format reads it, from the URL
/// comrak gives the link. comrak reads `\|` outside a table cell as an
/// escaped `|` in the URL and drops the `\`, but the format reads `|` as
/// the label separator there and keeps the `\` in the target, so
/// `[[Garden\|garden]]` in a paragraph leads to `Garden\`, as the
/// workspace's backlinks say. A `|` in the URL can only come from `\|`:
/// comrak ends the URL at any other, and in a table cell it reads the
/// `\|` as the separator. This puts the `\` back.
pub fn wikilink_target(url: &str) -> String {
    url.replace('|', "\\|")
}

impl<'ast> MdDoc {
    pub fn link_is_auto(&self, node: &'ast AstNode<'ast>, url: &str) -> bool {
        self.infix_range(node)
            .is_some_and(|r| &self.buffer[r] == url)
    }

    pub fn resolve_link(&self, url: &str) -> Option<ResolvedLink> {
        self.link_resolver.resolve_link(url)
    }

    pub fn link_state_for_url(&self, url: &str) -> LinkState {
        if self.leads_to_own_section(url) {
            return LinkState::Normal;
        }
        self.link_resolver.link_state(url)
    }

    pub fn link_state_for_wikilink(&self, url: &str) -> LinkState {
        if self.leads_to_own_section(url) {
            return LinkState::Normal;
        }
        self.link_resolver.wikilink_state(url)
    }

    /// Whether `target` has only a `#heading` or `#^id` part, and names a
    /// part of the note as its text is now.
    fn leads_to_own_section(&self, target: &str) -> bool {
        if !target.trim_start().starts_with('#') {
            return false;
        }
        self.cache.ensure_text_consistent(self.text_seq);
        let mut sections = self.cache.sections.borrow_mut();
        sections.get_or_insert_with(|| self.link_resolver.sections(self.text()))(target)
    }

    /// The `[[` link being typed at the caret, in text that takes links:
    /// the caret follows `[[` and what's typed after it, with no `|`,
    /// bracket or new line between them. `None` with a selection, in a
    /// read-only note, in plain text, and where text is literal, as in
    /// code, math and a link's destination.
    pub fn link_query(&mut self) -> Option<LinkQuery> {
        self.with_ast(|doc, root| doc.link_query_in(root))
    }

    /// [`Self::link_query`] in the parse `root` of the current text.
    pub(crate) fn link_query_in(&self, root: &'ast AstNode<'ast>) -> Option<LinkQuery> {
        let (anchor, caret) = self.buffer.current.selection;
        if self.plaintext || self.readonly || anchor != caret {
            return None;
        }
        let grapheme = |at: usize| &self.buffer[(Grapheme(at), Grapheme(at + 1))];
        let mut at = caret.0;
        let start = loop {
            if at == 0 || caret.0 - at > LINK_QUERY_REACH {
                return None;
            }
            at -= 1;
            match grapheme(at) {
                "[" if at > 0 && grapheme(at - 1) == "[" => break Grapheme(at + 1),
                found if ends_link_query(found) => return None,
                _ => {}
            }
        };
        let paragraphs = self
            .bounds
            .inline_paragraphs
            .find_containing(caret, true, true);
        if paragraphs.is_empty() {
            return None;
        }
        // Literal text takes no links. A wikilink does: the query may sit
        // in one.
        let typed = (start - 2, caret);
        let in_literal = root.descendants().any(|node| {
            !matches!(node.data.borrow().value, NodeValue::WikiLink(_))
                && self
                    .literal_range(node)
                    .is_some_and(|literal| literal.intersects(&typed, false))
        });
        if in_literal {
            return None;
        }
        let mut typed = self.buffer[(start, caret)].to_owned();
        // In a table cell, a `\` right before the `|` after the caret
        // escapes the pipe, and isn't part of the target.
        let last = self.buffer.current.segs.last_cursor_position();
        let backslashes = typed.chars().rev().take_while(|&c| c == '\\').count();
        if backslashes % 2 == 1
            && caret < last
            && &self.buffer[(caret, caret + 1)] == "|"
            && self.in_table_cell(root, start)
        {
            typed.pop();
        }
        Some(LinkQuery {
            typed,
            range: (start, caret),
        })
    }

    /// The edit that puts `link` in place of the `[[` link query in
    /// `root`. When `]]` closes the target, it replaces the whole target
    /// and keeps the `]]`. Inside a wikilink or an `![[embed]]` that `]]`
    /// closes on the line, it keeps the `|display text` or `#heading`
    /// right after the target too, and the `\` of a table cell's `\|`. A
    /// query past `#` replaces the heading after it whole, up to the `|`
    /// or `]]`. Anywhere else, or when a backtick or `*` comes before the
    /// `]]`, it replaces only what's typed and adds `]]`, so a later
    /// `#tag`, table pipe, bracket or markup on the line stays where it
    /// is. A `link` with a label, as an alias's `Garden|Backyard` holds,
    /// replaces the link's own label too and keeps its `#heading`. In a
    /// table cell, its `|` goes in as `\|`, so the cell stays whole.
    pub(crate) fn complete_link_event(
        &self,
        root: &'ast AstNode<'ast>,
        link: &str,
    ) -> Option<crate::input::Event> {
        use crate::input::{Event, Location, Region};
        let LinkQuery {
            typed,
            range: (start, caret),
        } = self.link_query_in(root)?;
        let separator = if link.contains('|') && self.in_table_cell(root, start) {
            r"\|"
        } else {
            "|"
        };
        let labeled = link.split_once('|');
        let link = link.replace('|', separator);
        let in_heading = typed.contains('#');
        let (replaced_end, text) = match self.closed_link_target_end(root, start, caret, in_heading)
        {
            Some((end, true)) => (end + 2, format!("{link}]]")),
            Some((end, false)) => match labeled.zip(self.link_close(root, start, caret)) {
                Some(((target, label), close)) => {
                    let heading = self.link_heading(end, close);
                    (close, format!("{target}{heading}{separator}{label}"))
                }
                None => (end, link),
            },
            None => (caret, format!("{link}]]")),
        };
        Some(Event::Replace {
            region: Region::BetweenLocations {
                start: Location::Grapheme(start),
                end: Location::Grapheme(replaced_end),
            },
            text,
            advance_cursor: true,
        })
    }

    /// The `#heading` or `#^block` that starts at `end`, right after a
    /// link's target, up to its label or the `]]` at `close`. Empty when
    /// the label comes first.
    fn link_heading(&self, end: Grapheme, close: Grapheme) -> String {
        let rest = &self.buffer[(end, close)];
        if !rest.starts_with('#') {
            return String::new();
        }
        let heading = rest.split('|').next().unwrap_or(rest);
        // A table cell's `\|` starts the label.
        let backslashes = heading.chars().rev().take_while(|&c| c == '\\').count();
        let heading = if backslashes % 2 == 1 && heading.len() < rest.len() {
            &heading[..heading.len() - 1]
        } else {
            heading
        };
        heading.to_owned()
    }

    /// Whether `at` sits in a table cell of `root`.
    fn in_table_cell(&self, root: &'ast AstNode<'ast>, at: Grapheme) -> bool {
        root.descendants().any(|node| {
            matches!(node.data.borrow().value, NodeValue::TableCell) && {
                let range = self.node_range(node);
                range.start() <= at && at <= range.end()
            }
        })
    }

    /// Where the target that starts at `start` and holds `caret` ends,
    /// with whether `]]` comes right after it rather than the `|` or `#`
    /// of a wikilink or embed that `]]` closes on the caret's line. With
    /// `in_heading`, the caret is past the target's `#`, and the heading
    /// after it counts as part of the target. `None` when no `]]` closes
    /// the target there, or when code or emphasis markup comes first:
    /// `]]` after it may belong to that markup.
    fn closed_link_target_end(
        &self,
        root: &'ast AstNode<'ast>,
        start: Grapheme,
        caret: Grapheme,
        in_heading: bool,
    ) -> Option<(Grapheme, bool)> {
        let last = self.buffer.current.segs.last_cursor_position();
        let mut end = caret;
        while end < last && !ends_closed_link_target(&self.buffer[(end, end + 1)], in_heading) {
            end += 1;
        }
        if end + 2 <= last && &self.buffer[(end, end + 2)] == "]]" {
            return Some((end, true));
        }
        if end == last || !matches!(&self.buffer[(end, end + 1)], "|" | "#") {
            return None;
        }
        let close = self.link_close(root, start, caret)?;
        if end >= close || self.buffer[(end, close)].contains(['\n', '\r']) {
            return None;
        }
        // In a table cell, `\|` starts the display text or size: the
        // backslash goes with the pipe and stays.
        let backslashes = (start.0..end.0)
            .rev()
            .take_while(|&at| &self.buffer[(Grapheme(at), Grapheme(at + 1))] == "\\")
            .count();
        let escaped = &self.buffer[(end, end + 1)] == "|" && backslashes % 2 == 1;
        Some((if escaped { end - 1 } else { end }, false))
    }

    /// Where the `]]` starts that closes the wikilink of `root`, or the
    /// `![[embed]]`, whose target starts at `start` and holds `caret`.
    fn link_close(
        &self,
        root: &'ast AstNode<'ast>,
        start: Grapheme,
        caret: Grapheme,
    ) -> Option<Grapheme> {
        let holds = |range: (Grapheme, Grapheme), open: usize| {
            range.start() + open == start && caret + 2 <= range.end()
        };
        let wikilink = root.descendants().find_map(|node| {
            let range = self.node_range(node);
            (matches!(node.data.borrow().value, NodeValue::WikiLink(_)) && holds(range, 2))
                .then_some(range)
        });
        // comrak parses no wikilink in an embed; the editor finds embeds
        // itself.
        let embed = || {
            self.bounds.spans.iter().find_map(|span| {
                (matches!(
                    span.kind,
                    SpanKind::Embed { .. } | SpanKind::ImageEmbed { .. }
                ) && holds(span.range, 3))
                .then_some(span.range)
            })
        };
        wikilink.or_else(embed).map(|range| range.end() - 2)
    }

    /// URL (or wikilink target) of the first link-like node whose source range
    /// intersects the current selection.
    pub fn selection_open_target(&mut self) -> Option<String> {
        let arena = Arena::new();
        let root = self.reparse(&arena);
        self.selected_link(root).map(|(url, _)| url)
    }

    /// [`Self::selection_open_target`] in the parse `root`, with whether
    /// the link is a wikilink.
    pub(crate) fn selected_link(&self, root: &'ast AstNode<'ast>) -> Option<(String, bool)> {
        let selection = self.buffer.current.selection;
        for node in root.descendants() {
            let (url, wikilink) = match &node.data.borrow().value {
                NodeValue::Link(l) | NodeValue::Image(l) => (l.url.clone(), false),
                NodeValue::WikiLink(nwl) => (wikilink_target(&nwl.url), true),
                _ => continue,
            };
            if !url.is_empty() && self.node_range(node).intersects(&selection, true) {
                return Some((url, wikilink));
            }
        }
        None
    }

    /// The selection that edits a link-like node's hidden part: an image's
    /// or labeled link's destination, a wikilink's interior, a bare
    /// autolink's whole URL. `true` if acting on it should force-reveal via
    /// `entered_atom` — a bare autolink *is* its URL, so there is no
    /// interior sub-range whose selection would reveal the source.
    pub fn atom_edit_selection(&self, node: &'ast AstNode<'ast>) -> ((Grapheme, Grapheme), bool) {
        let node_range = self.node_range(node);
        let is_image = matches!(node.data.borrow().value, NodeValue::Image(_));
        match &node.data.borrow().value {
            NodeValue::WikiLink(_) => ((node_range.start() + 2, node_range.end() - 2), false),
            NodeValue::Link(_) | NodeValue::Image(_) => {
                let url = node_link_url(node);
                if !is_image && !url.is_empty() && self.link_is_auto(node, &url) {
                    (node_range, true)
                } else {
                    // `[title](url)` / `![alt](url)` — the postfix is
                    // `](url)`; without a label there are no children (no
                    // postfix) and the url starts after the opening syntax.
                    let open_len = if is_image { 4 } else { 3 };
                    let url_range = match self.postfix_range(node) {
                        Some(postfix) => (postfix.start() + 2, postfix.end() - 1),
                        None => (node_range.start() + open_len, node_range.end() - 1),
                    };
                    if url_range.0 <= url_range.1 {
                        (url_range, false)
                    } else {
                        // degenerate: interior caret
                        let caret = node_range.start() + (open_len - 2);
                        ((caret, caret), false)
                    }
                }
            }
            _ => (node_range, false),
        }
    }

    /// What Return does when the caret stands in a Markdown link or image:
    /// jump past a link or image with an address, or unwrap a link whose
    /// address is empty or whitespace-only so pressing Return never leaves
    /// an empty `[text]()` link behind.
    pub(crate) fn newline_in_link_at_caret(
        &self,
        root: &'ast AstNode<'ast>,
    ) -> Option<LinkNewline> {
        let caret = self.selection_offset()?;
        root.descendants().find_map(|node| {
            let is_link = match node.data.borrow().value {
                NodeValue::Link(_) => true,
                NodeValue::Image(_) => false,
                _ => return None,
            };
            let node_range = self.node_range(node);
            if caret <= node_range.start() || caret >= node_range.end() {
                return None;
            }
            let (address, bare) = self.atom_edit_selection(node);
            if bare {
                return None;
            }
            let in_address = address.start() <= caret && caret <= address.end();
            if is_link && self.buffer[address].trim().is_empty() {
                let label_start = node_range.start() + 1;
                let label_end = match self.postfix_range(node) {
                    Some(postfix) => postfix.start(),
                    None => label_start,
                };
                let in_empty_label = label_start == label_end && caret == label_start;
                if in_address || in_empty_label {
                    let label = self.buffer[(label_start, label_end)].to_owned();
                    let label_len = label_end.0.saturating_sub(label_start.0);
                    return Some(LinkNewline::Unwrap {
                        range: node_range,
                        label,
                        caret: Grapheme(node_range.start().0 + label_len),
                    });
                }
            }
            in_address.then_some(LinkNewline::Exit(node_range.end()))
        })
    }

    /// With the whole of a link selected, select the part that edits it
    /// (see [`Self::atom_edit_selection`]) — the touch path into a link.
    pub fn enter_at_link(
        &mut self,
        root: &'ast AstNode<'ast>,
        operations: &mut Vec<Operation>,
    ) -> bool {
        let selection = self.buffer.current.selection;
        for node in root.descendants() {
            if !matches!(
                node.data.borrow().value,
                NodeValue::Link(_) | NodeValue::WikiLink(_)
            ) {
                continue;
            }
            let node_range = self.node_range(node);
            if selection != node_range {
                continue;
            }
            let (select, force_reveal) = self.atom_edit_selection(node);
            if force_reveal {
                self.entered_atom = Some(node_range);
            }
            operations.push(Operation::Select(select));
            return true;
        }
        false
    }
}

impl MdDoc {
    pub fn resolve_wikilink(&self, url: &str) -> Option<String> {
        self.link_resolver.resolve_wikilink(url)
    }
}

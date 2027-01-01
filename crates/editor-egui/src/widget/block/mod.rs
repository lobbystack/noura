use std::cell::RefCell;
use std::sync::{Arc, Mutex, RwLock};

use crate::widget::utils::wrap_layout::Format;

use comrak::nodes::{AstNode, NodeHeading, NodeValue};
use editor_core::links::wikilink_target;
use editor_core::offset_types::Grapheme;
use egui::{Pos2, Ui};

use crate::MdRender;

pub(crate) mod container;
pub(crate) mod drag;
pub(crate) mod leaf;
pub(crate) mod spacing;

impl<'ast> MdRender {
    /// Base writing direction for `node`: explicit document override (`dir:`
    /// frontmatter or host override) wins, otherwise UAX #9 first-strong
    /// detection on the block's first content line with strong characters,
    /// falling back to LTR. Code and HTML blocks stay LTR unless overridden
    /// explicitly by code content shaping.
    pub fn block_direction(&self, node: &'ast AstNode<'ast>) -> editor_core::bidi::Direction {
        use editor_core::bidi::{Direction, detect_paragraph_direction};

        let value = &node.data.borrow().value;
        if matches!(
            value,
            NodeValue::CodeBlock(_) | NodeValue::HtmlBlock(_) | NodeValue::ThematicBreak
        ) {
            return Direction::Ltr;
        }
        if let Some(dir) = self.effective_doc_direction() {
            return dir;
        }
        // Inspect the node's own source lines (stripping leading `# `, `- `,
        // `- [ ] `, `1. `, `> ` markers) so containers (quotes, list items,
        // task items) mirror consistently with their opening line.
        if let NodeValue::Table(_) = value {
            let mut saw_any = false;
            if let Some(header_row) = node.children().next() {
                for cell in header_row.children() {
                    if let Some(dir) =
                        detect_paragraph_direction(&self.buffer[self.node_range(cell)])
                    {
                        if dir.is_rtl() {
                            return Direction::Rtl;
                        }
                        saw_any = true;
                    }
                }
            }
            if saw_any {
                return Direction::Ltr;
            }
            return Direction::Ltr;
        }
        if let NodeValue::TableCell = value {
            let range = self.node_range(node);
            if let Some(dir) = detect_paragraph_direction(&self.buffer[range]) {
                return dir;
            }
            // Neutral-only cells (numbers, symbols) inherit their table's direction.
            return node
                .parent()
                .and_then(|row| row.parent())
                .map_or(Direction::Ltr, |table| self.block_direction(table));
        }
        let lines = self.node_lines(node);
        for line_idx in lines.0..lines.1 {
            let Some(&line) = self.bounds.source_lines.get(line_idx) else {
                break;
            };
            let node_line = self.node_line(node, line);
            if let Some(dir) = detect_paragraph_direction(&self.buffer[node_line]) {
                return dir;
            }
        }
        Direction::Ltr
    }

    pub fn width(&self, node: &'ast AstNode<'ast>) -> f32 {
        let parent = || node.parent().unwrap();
        let parent_width = || self.width(parent());
        // A container shifts its content by one indent unit iff it paints
        // a gutter column.
        let parent_indent = || {
            if self.is_gutter_level(parent()) {
                self.layout.indent
            } else {
                0.0
            }
        };
        // Clamp at 0: deeply nested containers at narrow doc widths
        // can drive `parent_width - parent_indent` negative; `show_block`
        // / `height` bail separately when width is genuinely too small.
        let indented_width = || (parent_width() - parent_indent()).max(0.0);

        let value = &node.data.borrow().value;
        let sp = &node.data.borrow().sourcepos;
        match value {
            NodeValue::FrontMatter(_) => unimplemented!("extension disabled"),
            NodeValue::Raw(_) => unreachable!("can only be created programmatically"),

            // container_block
            NodeValue::Alert(_) => unimplemented!("extension disabled"),
            NodeValue::BlockQuote => indented_width(),
            NodeValue::DescriptionItem(_) => unimplemented!("extension disabled"),
            NodeValue::DescriptionList => unimplemented!("extension disabled"),
            NodeValue::Document => self.width,
            NodeValue::FootnoteDefinition(_) => unimplemented!("extension disabled"),
            NodeValue::Item(_) => indented_width(),
            NodeValue::List(_) => indented_width(), // indentation handled by items
            NodeValue::MultilineBlockQuote(_) => unimplemented!("extension disabled"),
            NodeValue::Table(_) => indented_width(),
            NodeValue::TableRow(_) => indented_width(),
            NodeValue::TaskItem(_) => indented_width(),

            // inline
            NodeValue::Code(_)
            | NodeValue::Emph
            | NodeValue::Escaped
            | NodeValue::EscapedTag(_)
            | NodeValue::FootnoteReference(_)
            | NodeValue::Highlight
            | NodeValue::HtmlInline(_)
            | NodeValue::Image(_)
            | NodeValue::LineBreak
            | NodeValue::Link(_)
            | NodeValue::Math(_)
            | NodeValue::ShortCode(_)
            | NodeValue::SoftBreak
            | NodeValue::SpoileredText
            | NodeValue::Strikethrough
            | NodeValue::Strong
            | NodeValue::Subscript
            | NodeValue::Subtext
            | NodeValue::Superscript
            | NodeValue::Text(_)
            | NodeValue::Underline
            | NodeValue::WikiLink(_) => unimplemented!("not a block: {} {:?}", sp, value),

            // leaf_block
            NodeValue::CodeBlock(_) => indented_width(),
            NodeValue::DescriptionDetails => unimplemented!("extension disabled"),
            NodeValue::DescriptionTerm => unimplemented!("extension disabled"),
            NodeValue::Heading(_) => indented_width(),
            NodeValue::HtmlBlock(_) => indented_width(),
            NodeValue::Paragraph => indented_width(),
            NodeValue::TableCell => self.width_table_cell(node),
            NodeValue::ThematicBreak => indented_width(),
        }
    }

    pub fn height(&self, node: &'ast AstNode<'ast>) -> f32 {
        if let Some(cached) = self.get_cached_node_height(node) {
            return cached;
        }

        // Block too narrow to fit anything meaningful: render nothing.
        // `show_block` short-circuits on the same condition, so this
        // matches what gets painted.
        if self.width(node) < self.layout.row_height {
            self.set_cached_node_height(node, 0.0);
            return 0.0;
        }

        let value = &node.data.borrow().value;
        let sp = &node.data.borrow().sourcepos;
        let height = match value {
            NodeValue::FrontMatter(_) => unimplemented!("extension disabled"),
            NodeValue::Raw(_) => unreachable!("can only be created programmatically"),

            // container_block
            NodeValue::Alert(_) => unimplemented!("extension disabled"),
            NodeValue::BlockQuote => self.height_block_quote(node),
            NodeValue::DescriptionItem(_) => unimplemented!("extension disabled"),
            NodeValue::DescriptionList => unimplemented!("extension disabled"),
            NodeValue::Document => self.height_document(node),
            NodeValue::FootnoteDefinition(_) => unimplemented!("extension disabled"),
            NodeValue::Item(_) => self.height_item(node),
            NodeValue::List(_) => self.block_children_height(node),
            NodeValue::MultilineBlockQuote(_) => unimplemented!("extension disabled"),
            NodeValue::Table(_) => self.height_table(node),
            NodeValue::TableRow(_) => self.height_table_row(node),
            NodeValue::TaskItem(_) => self.height_task_item(node),

            // inline
            NodeValue::Subtext
            | NodeValue::Code(_)
            | NodeValue::Emph
            | NodeValue::Escaped
            | NodeValue::EscapedTag(_)
            | NodeValue::FootnoteReference(_)
            | NodeValue::Highlight
            | NodeValue::HtmlInline(_)
            | NodeValue::Image(_)
            | NodeValue::LineBreak
            | NodeValue::Link(_)
            | NodeValue::Math(_)
            | NodeValue::ShortCode(_)
            | NodeValue::SoftBreak
            | NodeValue::SpoileredText
            | NodeValue::Strikethrough
            | NodeValue::Strong
            | NodeValue::Subscript
            | NodeValue::Superscript
            | NodeValue::Text(_)
            | NodeValue::Underline
            | NodeValue::WikiLink(_) => unimplemented!("not a block: {} {:?}", sp, value),

            // leaf_block
            NodeValue::CodeBlock(node_code_block) => self.height_code_block(node, node_code_block),
            NodeValue::DescriptionDetails => unimplemented!("extension disabled"),
            NodeValue::DescriptionTerm => unimplemented!("extension disabled"),
            NodeValue::Heading(NodeHeading { setext, .. }) => self.height_heading(node, *setext),
            NodeValue::HtmlBlock(_) => self.height_html_block(node),
            NodeValue::Paragraph => self.height_paragraph(node),
            NodeValue::TableCell => self.height_table_cell(node),
            NodeValue::ThematicBreak => self.height_thematic_break(),
        };

        self.set_cached_node_height(node, height);

        height
    }

    /// Cheap height estimate keyed on char count × presumed char
    /// width, no cosmic-text shaping. Drifts from precise layout —
    /// safe for off-screen sizing (scrollbar) only; visible content
    /// must use [`Self::height`].
    pub fn height_approx(&self, node: &'ast AstNode<'ast>) -> f32 {
        if let Some(cached) = self.get_cached_node_height_approx(node) {
            return cached;
        }
        if self.width(node) < self.layout.row_height {
            self.set_cached_node_height_approx(node, 0.);
            return 0.;
        }
        let value = &node.data.borrow().value;
        let height = match value {
            NodeValue::Document
            | NodeValue::List(_)
            | NodeValue::BlockQuote
            | NodeValue::Item(_)
            | NodeValue::TaskItem(_)
            | NodeValue::Table(_)
            | NodeValue::TableRow(_) => {
                let mut total = 0.;
                for child in node.children() {
                    total += self.block_pre_spacing_height_approx(child);
                    total += self.height_approx(child);
                    total += self.block_post_spacing_height_approx(child);
                }
                total
            }
            NodeValue::Paragraph | NodeValue::Heading(_) | NodeValue::TableCell => {
                let row_height = self.row_height(node);
                let width = self.width(node).max(row_height);
                let mut chars = 0usize;
                // Approx doesn't shape inline content, so track image
                // height separately and `max` it in at the end.
                let mut image_height = 0.0f32;
                for d in node.descendants() {
                    match &d.data.borrow().value {
                        NodeValue::Text(t) => chars += t.chars().count(),
                        NodeValue::Code(c) => chars += c.literal.chars().count(),
                        NodeValue::HtmlInline(s) => chars += s.chars().count(),
                        NodeValue::Math(m) => chars += m.literal.chars().count(),
                        NodeValue::SoftBreak | NodeValue::LineBreak => chars += 1,
                        NodeValue::Image(link) => {
                            image_height = image_height
                                .max(self.embed_size(&link.url, width, self.image_dims(d)).y);
                        }
                        _ => {}
                    }
                }
                let char_width = row_height * 0.5;
                let chars_per_row = (width / char_width).floor().max(1.0) as usize;
                let rows = ((chars as f32) / chars_per_row as f32).ceil().max(1.0);
                let text_height =
                    rows * row_height + (rows - 1.0).max(0.0) * self.layout.row_spacing;
                text_height.max(image_height)
            }
            NodeValue::CodeBlock(_) | NodeValue::HtmlBlock(_) => {
                let row_height = self.row_height(node);
                let n = (self.node_last_line_idx(node) - self.node_first_line_idx(node) + 1) as f32;
                n * row_height + (n - 1.0).max(0.0) * self.layout.row_spacing
            }
            NodeValue::ThematicBreak => self.height_thematic_break(),
            _ => 0.,
        };
        self.set_cached_node_height_approx(node, height);
        height
    }

    pub(crate) fn show_block(&mut self, ui: &mut Ui, node: &'ast AstNode<'ast>, top_left: Pos2) {
        let ui = &mut self.node_ui(ui, node);

        // Block too narrow to fit anything meaningful: skip. `height`
        // returns 0 for the same condition so the layout stays aligned.
        if self.width(node) < self.layout.row_height {
            return;
        }

        let value = &node.data.borrow().value;
        let sp = &node.data.borrow().sourcepos;
        match value {
            NodeValue::FrontMatter(_) => unimplemented!("extension disabled"),
            NodeValue::Raw(_) => unreachable!("can only be created programmatically"),

            // container_block
            NodeValue::Alert(_) => unimplemented!("extension disabled"),
            NodeValue::BlockQuote => self.show_block_quote(ui, node, top_left),
            NodeValue::DescriptionItem(_) => unimplemented!("extension disabled"),
            NodeValue::DescriptionList => unimplemented!("extension disabled"),
            NodeValue::Document => self.show_document(ui, node, top_left),
            NodeValue::FootnoteDefinition(_) => unimplemented!("extension disabled"),
            NodeValue::Item(_) => self.show_item(ui, node, top_left),
            NodeValue::List(_) => self.show_block_children(ui, node, top_left),
            NodeValue::MultilineBlockQuote(_) => unimplemented!("extension disabled"),
            NodeValue::Table(_) => self.show_table(ui, node, top_left),
            NodeValue::TableRow(is_header_row) => {
                self.show_table_row(ui, node, top_left, *is_header_row)
            }
            NodeValue::TaskItem(node_task_item) => {
                self.show_task_item(ui, node, top_left, node_task_item)
            }

            // inline
            NodeValue::Subtext
            | NodeValue::Code(_)
            | NodeValue::Emph
            | NodeValue::Escaped
            | NodeValue::EscapedTag(_)
            | NodeValue::FootnoteReference(_)
            | NodeValue::Highlight
            | NodeValue::HtmlInline(_)
            | NodeValue::Image(_)
            | NodeValue::LineBreak
            | NodeValue::Link(_)
            | NodeValue::Math(_)
            | NodeValue::ShortCode(_)
            | NodeValue::SoftBreak
            | NodeValue::SpoileredText
            | NodeValue::Strikethrough
            | NodeValue::Strong
            | NodeValue::Subscript
            | NodeValue::Superscript
            | NodeValue::Text(_)
            | NodeValue::Underline
            | NodeValue::WikiLink(_) => unimplemented!("not a block: {} {:?}", sp, value),

            // leaf_block
            NodeValue::CodeBlock(node_code_block) => {
                self.show_code_block(ui, node, top_left, node_code_block)
            }
            NodeValue::DescriptionDetails => unimplemented!("extension disabled"),
            NodeValue::DescriptionTerm => unimplemented!("extension disabled"),
            NodeValue::Heading(NodeHeading { setext, .. }) => {
                self.show_heading(ui, node, top_left, *setext)
            }
            NodeValue::HtmlBlock(_) => self.show_html_block(ui, node, top_left),
            NodeValue::Paragraph => self.show_paragraph(ui, node, top_left),
            NodeValue::TableCell => self.show_table_cell(ui, node, top_left),
            NodeValue::ThematicBreak => self.show_thematic_break(ui, node, top_left),
        }
    }
}

/// height inputs: `[width_seq, embeds_seq, reveal_seq]`. Text-
/// change invalidation is handled wholesale by [`LayoutCache::ensure_text_consistent`]
/// before any read, so text_seq isn't part of the per-entry stamp.
pub type HeightDeps = [u64; 3];

/// A link or an image in the note, wherever it stands.
#[derive(Clone, Debug)]
pub struct Target {
    pub range: (Grapheme, Grapheme),
    pub url: String,
    pub kind: TargetKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetKind {
    Link,
    WikiLink,
    Image,
}

#[derive(Default)]
pub struct LayoutCache {
    pub height: RefCell<editor_core::doc::NodeMap<editor_core::doc::NodeKey, (f32, HeightDeps)>>,
    pub height_approx:
        RefCell<editor_core::doc::NodeMap<editor_core::doc::NodeKey, (f32, HeightDeps)>>,

    /// Every link and image of the note, listed once per text.
    targets: RefCell<Option<Arc<[Target]>>>,

    /// The document's `bounds_seq` this cache was last consistent with,
    /// which moves when the text changes or a new parse of it arrives.
    /// Drives wholesale invalidation in [`Self::ensure_text_consistent`] —
    /// text changes can affect any entry (an AST re-parse shifts sourcepos
    /// keys), so per-entry
    /// stamping wouldn't help. Text-derived values live in `editor-core`'s
    /// `TextCache`.
    pub text_seq: std::cell::Cell<u64>,

    /// How many times [`MdRender::targets`] visited the whole note.
    #[cfg(test)]
    pub target_walks: std::cell::Cell<u32>,
}

impl LayoutCache {
    /// Full clear for width/resize changes where everything must be recomputed.
    pub fn clear(&self) {
        self.height.borrow_mut().clear();
        self.height_approx.borrow_mut().clear();
    }

    /// Wipe and re-stamp if `current` differs from the cache's recorded
    /// text_seq. Called once per [`MdRender::reparse`] so reads in the
    /// rest of the frame can rely on the cache reflecting current text.
    pub fn ensure_text_consistent(&self, current: u64) {
        if self.text_seq.get() != current {
            self.clear();
            self.targets.replace(None);
            self.text_seq.set(current);
        }
    }
}

impl MdRender {
    /// Every link and image in the tree under `root`, in order. The first
    /// call after the text changes visits the whole note; the frames until
    /// the next change don't.
    pub fn targets<'ast>(&self, root: &'ast AstNode<'ast>) -> Arc<[Target]> {
        if let Some(targets) = &*self.layout_cache.targets.borrow() {
            return targets.clone();
        }
        #[cfg(test)]
        self.layout_cache
            .target_walks
            .set(self.layout_cache.target_walks.get() + 1);
        let targets: Arc<[Target]> = root
            .descendants()
            .filter_map(|node| {
                let (url, kind) = match &node.data.borrow().value {
                    NodeValue::WikiLink(link) => (wikilink_target(&link.url), TargetKind::WikiLink),
                    NodeValue::Link(link) => (link.url.clone(), TargetKind::Link),
                    NodeValue::Image(link) => (link.url.clone(), TargetKind::Image),
                    _ => return None,
                };
                Some(Target {
                    range: self.node_range(node),
                    url,
                    kind,
                })
            })
            .collect();
        self.layout_cache.targets.replace(Some(targets.clone()));
        targets
    }

    /// Look up or shape a glyphon buffer for the given text and formatting.
    /// Delegates to the shared GlyphonCache so the same shaped buffer is reused
    /// across frames (and across widgets).
    /// Default wrap mode: word boundaries preferred, glyph boundaries as a
    /// fallback for over-wide single tokens. This is what `split_rows` reaches
    /// for first when discovering row breaks.
    pub fn upsert_glyphon_buffer(
        &self,
        text: &str,
        font_size: f32,
        line_height: f32,
        width: f32,
        format: &Format,
    ) -> Arc<RwLock<glyphon::Buffer>> {
        self.upsert_glyphon_buffer_inner(
            text,
            font_size,
            line_height,
            width,
            format,
            glyphon::Wrap::WordOrGlyph,
        )
    }

    fn upsert_glyphon_buffer_inner(
        &self,
        text: &str,
        font_size: f32,
        line_height: f32,
        width: f32,
        format: &Format,
        wrap_mode: glyphon::Wrap,
    ) -> Arc<RwLock<glyphon::Buffer>> {
        let font_system = self
            .ctx
            .data(|d| d.get_temp::<Arc<Mutex<glyphon::FontSystem>>>(egui::Id::NULL))
            .unwrap();
        let glyphon_cache = self
            .ctx
            .data(|d| {
                d.get_temp::<Arc<Mutex<crate::widgets::glyphon_cache::GlyphonCache>>>(
                    egui::Id::NULL,
                )
            })
            .unwrap();

        let ppi = self.ctx.pixels_per_point();
        let font_size = font_size * ppi;
        let line_height = line_height * ppi;
        let width = width * ppi;

        use crate::widgets::glyphon_cache::*;
        // Fold wrap mode into the cache key via low-bit nudges to width.
        // Three modes need three distinct keys — a sub-ULP perturbation of
        // an already-quantized pixel value, harmless to layout but enough
        // to separate cache entries.
        let width_bits = match wrap_mode {
            glyphon::Wrap::WordOrGlyph => width.to_bits(),
            glyphon::Wrap::None => width.to_bits() ^ 1,
            glyphon::Wrap::Glyph => width.to_bits() ^ 2,
            _ => width.to_bits() ^ 3,
        };
        let key = GlyphonCacheKey::single(
            text,
            format.family.glyphon_cache_family(),
            format.bold,
            format.italic,
            Some(format.color.to_array()),
            font_size.to_bits(),
            line_height.to_bits(),
            width_bits,
        );

        let fs = Arc::clone(&font_system);
        let mut cache = glyphon_cache.lock().unwrap();
        cache.observe(CacheStamp::of(&self.ctx));
        cache.get_or_shape(key, move || {
            let attrs = glyphon::Attrs::new()
                .family(format.family.glyphon_family())
                .weight(if format.bold {
                    glyphon::Weight::SEMIBOLD
                } else {
                    glyphon::Weight::NORMAL
                })
                .style(if format.italic {
                    glyphon::Style::Italic
                } else {
                    glyphon::Style::Normal
                });
            let metrics = glyphon::Metrics::new(font_size, line_height);
            let mut guard = fs.lock().unwrap();
            let mut b = glyphon::Buffer::new(&mut guard, metrics);
            b.set_size(Some(width), None);
            // Default cosmic-text tab stop is 8 char-widths; 4 reads
            // closer to a code-editor tab.
            b.set_tab_width(4);
            b.set_text(text, &attrs, glyphon::Shaping::Advanced, None);
            b.set_wrap(wrap_mode);
            b.shape_until_scroll(&mut guard, false);
            b
        })
    }
}

/// The estimated height of each top-level block's row, with its spacing:
/// what the scroll area sums every frame. An in-place reparse replaces the
/// rows of the blocks it reparsed and keeps the rest.
#[derive(Default)]
pub struct RowApprox {
    /// `bounds_seq` and the estimates' own dependencies the rows hold for.
    deps: Option<(u64, HeightDeps)>,
    rows: Vec<Option<f32>>,
}

impl<'ast> MdRender {
    /// The estimated height of the row of top-level block `index`, `node`,
    /// one of `count` blocks.
    pub fn row_approx(&self, index: usize, node: &'ast AstNode<'ast>, count: usize) -> f32 {
        let deps = (self.doc.bounds_seq, self.approx_deps());
        {
            let mut cache = self.row_approx.borrow_mut();
            if cache.deps != Some(deps) {
                let edit = self.doc.last_block_edit();
                match (cache.deps, edit) {
                    (Some((from, old_deps)), Some(edit))
                        if from == edit.from_bounds_seq
                            && deps.0 == edit.to_bounds_seq
                            && old_deps == deps.1
                            && edit.old_blocks.end <= cache.rows.len() =>
                    {
                        let new = edit.new_blocks.clone();
                        cache.rows.splice(
                            edit.old_blocks.clone(),
                            std::iter::repeat_n(None, new.len()),
                        );
                        // The blocks on either side: one's spacing reaches
                        // the run, the other can become the last block.
                        if let Some(row) = cache.rows.get_mut(new.end) {
                            *row = None;
                        }
                        if let Some(row) =
                            new.start.checked_sub(1).and_then(|i| cache.rows.get_mut(i))
                        {
                            *row = None;
                        }
                    }
                    _ => cache.rows.clear(),
                }
                cache.rows.resize(count, None);
                cache.deps = Some(deps);
            }
            if let Some(Some(height)) = cache.rows.get(index) {
                return *height;
            }
        }
        let height = self.block_pre_spacing_height_approx(node)
            + self.height_approx(node)
            + self.block_post_spacing_height_approx(node);
        if let Some(row) = self.row_approx.borrow_mut().rows.get_mut(index) {
            *row = Some(height);
        }
        height
    }

    fn height_deps(&self) -> HeightDeps {
        [self.width_seq, self.content_seq(), self.reveal_seq]
    }

    /// Changes whenever loaded content or a link's answer could change a
    /// block's size: an image finishing loading, or an embedded note
    /// changing or appearing.
    pub fn content_seq(&self) -> u64 {
        self.embeds.seq()
            ^ self.link_resolver.seq().rotate_left(32)
            ^ self.math.seq().wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ self.diagrams.seq().wrapping_mul(0x517C_C1B7_2722_0A95)
    }

    /// An estimate counts characters rather than laying text out, so the
    /// syntax the caret reveals doesn't change it, and moving the caret
    /// keeps every estimate.
    fn approx_deps(&self) -> HeightDeps {
        [self.width_seq, self.embeds.seq(), 0]
    }

    pub fn get_cached_node_height(&self, node: &'ast AstNode<'ast>) -> Option<f32> {
        let key = editor_core::MdDoc::pack_node_key(node);
        let deps = self.height_deps();
        let cache = self.layout_cache.height.borrow();
        let (v, stamps) = cache.get(&key)?;
        (*stamps == deps).then_some(*v)
    }

    pub fn set_cached_node_height(&self, node: &'ast AstNode<'ast>, height: f32) {
        let key = editor_core::MdDoc::pack_node_key(node);
        let deps = self.height_deps();
        self.layout_cache
            .height
            .borrow_mut()
            .insert(key, (height, deps));
    }

    pub fn get_cached_node_height_approx(&self, node: &'ast AstNode<'ast>) -> Option<f32> {
        let key = editor_core::MdDoc::pack_node_key(node);
        let deps = self.approx_deps();
        let cache = self.layout_cache.height_approx.borrow();
        let (v, stamps) = cache.get(&key)?;
        (*stamps == deps).then_some(*v)
    }

    pub fn set_cached_node_height_approx(&self, node: &'ast AstNode<'ast>, height: f32) {
        let key = editor_core::MdDoc::pack_node_key(node);
        let deps = self.approx_deps();
        self.layout_cache
            .height_approx
            .borrow_mut()
            .insert(key, (height, deps));
    }
}

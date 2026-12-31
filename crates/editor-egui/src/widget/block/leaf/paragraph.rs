use comrak::nodes::{AstNode, NodeValue};
use editor_core::blocks::ChildIndex;
use editor_core::offset_types::{Grapheme, RangeExt, RangeIterExt as _};
use editor_core::resolvers::EmbeddedNote;
use editor_core::spans::{InlineSpan, SpanKind};
use egui::{Pos2, Rect, Ui};

use crate::MdRender;
use crate::resolvers::MathMetrics;
use crate::widget::utils::wrap_layout::{
    EmbedKind, Fragment, FragmentContent, FragmentInset, Layout,
};

const DISPLAY_MATH_PAD: f32 = 12.0;
const DISPLAY_MATH_SCALE: f32 = 1.25;

struct DisplayMathSpan {
    range: (Grapheme, Grapheme),
    end_line: usize,
    latex: String,
    font_size: f32,
    metrics: MathMetrics,
}

impl<'ast> MdRender {
    /// Extract unmodified source lines inside `range` within `node`, stripping
    /// any enclosing blockquote or list prefixes on each line. This avoids
    /// `comrak`'s `math.literal`, which keeps `lookahead.rs` stand-in bytes.
    fn extract_paragraph_lines(
        &self,
        node: &'ast AstNode<'ast>,
        range: (Grapheme, Grapheme),
    ) -> String {
        let mut out = String::new();
        for (i, line_idx) in self.range_lines(range).iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            let line = self.bounds.source_lines[line_idx];
            let slice = self.node_line(node, line).trim(&range);
            if !slice.is_empty() {
                out.push_str(&self.buffer[slice]);
            }
        }
        out
    }

    fn measure_display_math(
        &self,
        node: &'ast AstNode<'ast>,
        range: (Grapheme, Grapheme),
        end_line: usize,
        latex: String,
    ) -> Option<DisplayMathSpan> {
        let font_size = self.layout.row_height * DISPLAY_MATH_SCALE;
        let metrics = self.math.measure(&latex, true, font_size)?;
        let max_width = self.width(node).max(1.0);
        let scale = if metrics.width > max_width {
            max_width / metrics.width
        } else {
            1.0
        };
        let scaled = MathMetrics {
            width: metrics.width * scale,
            ascent: metrics.ascent * scale,
            descent: metrics.descent * scale,
        };
        Some(DisplayMathSpan {
            range,
            end_line,
            latex,
            font_size: font_size * scale,
            metrics: scaled,
        })
    }

    /// A `$$...$$` display-math child starting on `line_idx` that occupies
    /// its own line(s) with only whitespace before its opening `$$` and after
    /// its closing `$$`.
    fn display_math_on_line(
        &self,
        node: &'ast AstNode<'ast>,
        children: &ChildIndex<'ast>,
        line_idx: usize,
    ) -> Option<DisplayMathSpan> {
        let line = self.bounds.source_lines[line_idx];
        let node_line = self.node_line(node, line);
        let child = children.touching(node_line).iter().copied().find(|&c| {
            matches!(&c.data.borrow().value, NodeValue::Math(m) if m.display_math)
                && self.range_lines(self.node_range(c)).start() == line_idx
        })?;
        if self.node_revealed(child) {
            return None;
        }
        let child_range = self.node_range(child);
        let child_lines = self.range_lines(child_range);
        let end_line = child_lines.end().checked_sub(1)?;
        let end_node_line = self.node_line(node, self.bounds.source_lines[end_line]);
        if !self.buffer[(
            node_line.start(),
            child_range.start().max(node_line.start()),
        )]
            .trim()
            .is_empty()
            || !self.buffer[(
                child_range.end().min(end_node_line.end()),
                end_node_line.end(),
            )]
                .trim()
                .is_empty()
        {
            return None;
        }
        let [open, close] = self.math_delimiters(child);
        let raw_range = (open.end(), close.start().max(open.end()));
        let latex = self.extract_paragraph_lines(node, raw_range);
        self.measure_display_math(node, child_range, end_line, latex)
    }

    fn show_display_math_span(
        &mut self,
        ui: &mut Ui,
        node: &'ast AstNode<'ast>,
        line: (Grapheme, Grapheme),
        top_left: Pos2,
        span: DisplayMathSpan,
    ) -> f32 {
        let available_width = self.width(node);
        let block_height =
            span.metrics.height().max(self.layout.row_height) + 2.0 * DISPLAY_MATH_PAD;
        let block_rect = Rect::from_min_size(top_left, egui::vec2(available_width, block_height));
        let formula_x = top_left.x + ((available_width - span.metrics.width) * 0.5).max(0.0);
        let formula_y = top_left.y + (block_height - span.metrics.height()) * 0.5;
        let formula_rect = Rect::from_min_size(
            egui::pos2(formula_x, formula_y),
            egui::vec2(span.metrics.width, span.metrics.height()),
        );
        let color = self.theme.neutral_fg();
        let math_ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(formula_rect));
        self.math.show(
            math_ui,
            &span.latex,
            true,
            span.font_size,
            color,
            formula_rect,
        );
        self.show_block_line_prefixes(ui, node, line, top_left, block_height);
        self.fragments.push(Fragment {
            rect: block_rect,
            content_inset: FragmentInset::default(),
            source_range: span.range,
            style_stack: Vec::new(),
            content: FragmentContent::Embed {
                url: span.latex.clone(),
                kind: EmbedKind::Math {
                    display: true,
                    font_size_bits: span.font_size.to_bits(),
                    color,
                },
            },
            atomic: true,
            interaction: None,
            far: false,
            is_rtl_row: self.block_direction(node).is_rtl(),
        });
        self.bounds.wrap_lines.push(span.range);
        ui.ctx()
            .accesskit_node_builder(ui.scope_id().with(("md_embed", span.range)), |access| {
                access.set_role(egui::accesskit::Role::Math);
                access.set_label(span.latex);
                access.set_bounds(egui::accesskit::Rect {
                    x0: block_rect.min.x.into(),
                    y0: block_rect.min.y.into(),
                    x1: block_rect.max.x.into(),
                    y1: block_rect.max.y.into(),
                });
            });
        if ui.ctx().os() != egui::os::OperatingSystem::IOS {
            let sel = self
                .in_progress_selection
                .unwrap_or(self.buffer.current.selection);
            if !sel.is_empty() && sel.contains_range(&span.range, true, true) {
                let tint = self.theme.accent().gamma_multiply(0.35);
                ui.painter()
                    .rect_filled(block_rect, egui::CornerRadius::same(8), tint);
            }
        }
        block_height
    }

    pub fn height_paragraph(&self, node: &'ast AstNode<'ast>) -> f32 {
        let mut result = 0.;
        let children = self.child_index(node);
        let node_lines = self.node_lines(node);
        let last_line_idx = self.node_last_line_idx(node);
        let mut line_idx = node_lines.start();
        while line_idx < node_lines.end() {
            if let Some(span) = self.display_math_on_line(node, &children, line_idx) {
                result +=
                    span.metrics.height().max(self.layout.row_height) + 2.0 * DISPLAY_MATH_PAD;
                if span.end_line != last_line_idx {
                    result += self.layout.block_spacing;
                }
                line_idx = span.end_line + 1;
            } else {
                let line = self.bounds.source_lines[line_idx];
                let node_line = self.node_line(node, line);
                result += self.height_paragraph_line(node, &children, node_line);
                if line_idx != last_line_idx {
                    result += self.layout.block_spacing;
                }
                line_idx += 1;
            }
        }

        result
    }

    /// Build a `Layout` for one paragraph line. Shared by height +
    /// show passes — both consume the resulting `WrapUnitLayout`.
    /// Walks the paragraph's pre/infix/post slices (handles leading/
    /// trailing whitespace per CommonMark "raw content" rule), and
    /// recurses into inline children for the inline range.
    fn layout_paragraph_line(
        &self,
        node: &'ast AstNode<'ast>,
        children: &ChildIndex<'ast>,
        node_line: (Grapheme, Grapheme),
    ) -> Layout {
        let children = children.touching(node_line);
        let mut layout = Layout::new(node_line);
        layout.set_direction(self.block_direction(node));
        if let Some((pre_node, pre_children, _, post_children, post_node)) =
            self.split_range_among(node, children.iter().copied(), node_line)
        {
            let fmt = self.text_format(node);
            if !pre_node.is_empty() {
                layout.push_source(pre_node, &self.buffer[pre_node], fmt.clone());
            }
            if !pre_children.is_empty() {
                layout.push_source(pre_children, &self.buffer[pre_children], fmt.clone());
            }
            for child in children {
                self.layout_inline(&mut layout, child, node_line);
            }
            if !post_children.is_empty() {
                layout.push_source(post_children, &self.buffer[post_children], fmt.clone());
            }
            if !post_node.is_empty() {
                layout.push_source(post_node, &self.buffer[post_node], fmt);
            }
        } else {
            // Empty paragraph line such as in `- [ ] \n  x`.
            let fmt = self.text_format(node);
            layout.push_source(node_line, &self.buffer[node_line], fmt);
        }
        layout
    }

    /// The note embed a paragraph line draws as a block: an `![[note]]`
    /// alone on the line, away from the caret, whose note the embedding
    /// app found.
    fn block_embed(&self, node_line: (Grapheme, Grapheme)) -> Option<(InlineSpan, EmbeddedNote)> {
        self.spans_in(node_line).find_map(|span| {
            if !matches!(span.kind, SpanKind::Embed { alone: true, .. })
                || !node_line.contains_range(&span.range, true, true)
                || self.span_revealed(span)
            {
                return None;
            }
            self.embedded_note(span).map(|note| (span.clone(), note))
        })
    }

    pub fn height_paragraph_line(
        &self,
        node: &'ast AstNode<'ast>,
        children: &ChildIndex<'ast>,
        node_line: (Grapheme, Grapheme),
    ) -> f32 {
        if let Some((span, note)) = self.block_embed(node_line) {
            return self.height_embed_block(node, &span, &note);
        }
        let width = self.width(node);
        let layout = self.layout_paragraph_line(node, children, node_line);
        self.compute_layout_from(layout, width, self.layout.row_height)
            .height
    }

    pub fn show_paragraph(&mut self, ui: &mut Ui, node: &'ast AstNode<'ast>, mut top_left: Pos2) {
        let children = self.child_index(node);
        let node_lines = self.node_lines(node);
        let mut line_idx = node_lines.start();
        while line_idx < node_lines.end() {
            let line = self.bounds.source_lines[line_idx];
            if let Some(span) = self.display_math_on_line(node, &children, line_idx) {
                let end_line = span.end_line;
                let block_height = self.show_display_math_span(ui, node, line, top_left, span);
                top_left.y += block_height + self.layout.block_spacing;
                line_idx = end_line + 1;
            } else {
                let node_line = self.node_line(node, line);
                let line_height = self.height_paragraph_line(node, &children, node_line);
                self.show_paragraph_line(ui, node, &children, top_left, node_line);
                self.show_block_line_prefixes(ui, node, line, top_left, self.layout.row_height);
                top_left.y += line_height + self.layout.block_spacing;
                line_idx += 1;
            }
        }
    }

    pub fn show_paragraph_line(
        &mut self,
        ui: &mut Ui,
        node: &'ast AstNode<'ast>,
        children: &ChildIndex<'ast>,
        top_left: Pos2,
        node_line: (Grapheme, Grapheme),
    ) {
        if let Some((span, note)) = self.block_embed(node_line) {
            self.show_embed_block(ui, node, top_left, &span, &note);
            return;
        }
        let width = self.width(node);
        let layout = self.layout_paragraph_line(node, children, node_line);
        let result = self.compute_layout_from(layout, width, self.layout.row_height);
        self.show_wrap_layout(ui, top_left, &result);
    }
}

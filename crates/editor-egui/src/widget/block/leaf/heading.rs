use comrak::nodes::AstNode;
use editor_core::offset_types::{Grapheme, RangeExt as _, RangeIterExt as _};
use egui::{Pos2, Ui};

use crate::MdRender;
use crate::widget::inline::Response;
use crate::widget::utils::wrap_layout::Layout;

impl<'ast> MdRender {
    /// A heading's size, from the body's: 28, 22 and 18 points over
    /// 16-point text, then body-sized and smaller. Headings are bold, so
    /// weight carries the hierarchy and size needn't shout.
    pub fn heading_row_height(&self, level: u8) -> f32 {
        self.layout.row_height
            * match level {
                6 => 0.85,
                5 => 0.875,
                4 => 1.0,
                3 => 1.125,
                2 => 1.375,
                _ => 1.75,
            }
    }

    pub fn height_heading(&self, node: &'ast AstNode<'ast>, setext: bool) -> f32 {
        if setext {
            self.height_setext_heading(node)
        } else {
            self.height_atx_heading(node)
        }
    }

    /// Build `Layout` for a setext heading's content line (non-underline
    /// row of a setext heading). When syntax is revealed, leading
    /// indentation and the source-line prefix come through as syntax-
    /// formatted text; otherwise just the inline children.
    fn layout_setext_heading_line(
        &self,
        node: &'ast AstNode<'ast>,
        node_line: (Grapheme, Grapheme),
        reveal: bool,
    ) -> Layout {
        let mut layout = Layout::new(node_line);
        layout.set_direction(self.block_direction(node));
        let Some((indentation, prefix, _, postfix_whitespace, _)) =
            self.split_range(node, node_line)
        else {
            // A line that holds no inline child, such as the lone backslash
            // in `\\\n*\n- `.
            layout.push_source(node_line, &self.buffer[node_line], self.text_format(node));
            return layout;
        };
        if reveal {
            if !indentation.is_empty() {
                layout.push_source(
                    indentation,
                    &self.buffer[indentation],
                    self.text_format_syntax(),
                );
            }
            if !prefix.is_empty() {
                layout.push_source(prefix, &self.buffer[prefix], self.text_format_syntax());
            }
        }
        self.layout_inline_children(&mut layout, node, node_line);
        if reveal && !postfix_whitespace.is_empty() {
            layout.push_source(
                postfix_whitespace,
                &self.buffer[postfix_whitespace],
                self.text_format(node),
            );
        }
        layout
    }

    // https://github.github.com/gfm/#setext-headings
    fn height_setext_heading(&self, node: &'ast AstNode<'ast>) -> f32 {
        let width = self.width(node);
        let row_height = self.row_height(node);
        let reveal = self.reveal_setext_syntax(node);
        let mut result = 0.;

        let last_line_idx = self.node_last_line_idx(node);
        for line_idx in self.node_lines(node).iter() {
            let line = self.bounds.source_lines[line_idx];
            let node_line = self.node_line(node, line);

            if line_idx < last_line_idx {
                result += self.height_setext_heading_line(node, node_line, reveal);
                result += self.layout.row_spacing;
            } else if reveal {
                // setext heading underline as its own wrap unit
                let underline = self.compute_section_layout_new(
                    node_line,
                    width,
                    row_height,
                    self.text_format_syntax(),
                );
                result += underline.height;
                result += self.layout.row_spacing;
            }
        }

        result - self.layout.row_spacing
    }

    pub fn height_setext_heading_line(
        &self,
        node: &'ast AstNode<'ast>,
        node_line: (Grapheme, Grapheme),
        reveal: bool,
    ) -> f32 {
        let width = self.width(node);
        let row_height = self.row_height(node);
        let layout = self.layout_setext_heading_line(node, node_line, reveal);
        self.compute_layout_from(layout, width, row_height).height
    }

    /// Build `Layout` for an ATX heading line (`# heading`).
    /// Indentation + prefix `#`s + inline children + postfix
    /// whitespace, with syntax visibility driven by reveal. Empty
    /// heading falls back to rendering the whole line as syntax
    /// (Obsidian-inspired).
    fn layout_atx_heading_line(
        &self,
        node: &'ast AstNode<'ast>,
        node_line: (Grapheme, Grapheme),
        reveal: bool,
    ) -> Layout {
        let mut layout = Layout::new(node_line);
        layout.set_direction(self.block_direction(node));
        if let Some((indentation, prefix_range, _, postfix_range, _)) =
            self.split_range(node, node_line)
        {
            if reveal {
                if !indentation.is_empty() {
                    layout.push_source(
                        indentation,
                        &self.buffer[indentation],
                        self.text_format_syntax(),
                    );
                }
                if !prefix_range.is_empty() {
                    layout.push_source(
                        prefix_range,
                        &self.buffer[prefix_range],
                        self.text_format_syntax(),
                    );
                }
            }
            if self.infix_range(node).is_some() {
                self.layout_inline_children(&mut layout, node, node_line);
            }
            if reveal && !postfix_range.is_empty() {
                layout.push_source(
                    postfix_range,
                    &self.buffer[postfix_range],
                    self.text_format(node),
                );
            }
        } else {
            layout.push_source(
                node_line,
                &self.buffer[node_line],
                self.text_format_syntax(),
            );
        }
        layout
    }

    // https://github.github.com/gfm/#atx-headings
    fn height_atx_heading(&self, node: &'ast AstNode<'ast>) -> f32 {
        let width = self.width(node);
        let row_height = self.row_height(node);
        let line = self.node_first_line(node); // more like node_ONLY_line amirite?
        let node_line = self.node_line(node, line);
        let reveal = self.range_revealed(line, true);
        let layout = self.layout_atx_heading_line(node, node_line, reveal);
        self.compute_layout_from(layout, width, row_height).height
    }

    pub fn show_heading(
        &mut self,
        ui: &mut Ui,
        node: &'ast AstNode<'ast>,
        top_left: Pos2,
        setext: bool,
    ) {
        if setext {
            self.show_setext_heading(ui, node, top_left);
        } else {
            self.show_atx_heading(ui, node, top_left);
        }
    }

    // https://github.github.com/gfm/#setext-headings
    fn show_setext_heading(
        &mut self,
        ui: &mut Ui,
        node: &'ast AstNode<'ast>,
        mut top_left: Pos2,
    ) -> Response {
        let resp = Default::default();
        let width = self.width(node);
        let row_height = self.row_height(node);
        let reveal = self.reveal_setext_syntax(node);

        let last_line_idx = self.node_last_line_idx(node);
        for line_idx in self.node_lines(node).iter() {
            let line = self.bounds.source_lines[line_idx];
            let node_line = self.node_line(node, line);

            if line_idx < last_line_idx {
                let layout = self.layout_setext_heading_line(node, node_line, reveal);
                let result = self.compute_layout_from(layout, width, row_height);
                let h = result.height;
                self.show_wrap_layout(ui, top_left, &result);
                self.show_block_line_prefixes(ui, node, line, top_left, row_height);
                top_left.y += h;
                top_left.y += self.layout.row_spacing;
            } else if reveal {
                let underline = self.compute_section_layout_new(
                    node_line,
                    width,
                    row_height,
                    self.text_format_syntax(),
                );
                let h = underline.height;
                self.show_wrap_layout(ui, top_left, &underline);
                self.show_block_line_prefixes(ui, node, line, top_left, row_height);
                top_left.y += h;
                top_left.y += self.layout.row_spacing;
            }
        }

        resp
    }

    // https://github.github.com/gfm/#atx-headings
    fn show_atx_heading(
        &mut self,
        ui: &mut Ui,
        node: &'ast AstNode<'ast>,
        top_left: Pos2,
    ) -> Response {
        let resp = Default::default();
        let width = self.width(node);
        let row_height = self.row_height(node);
        let line = self.node_first_line(node); // more like node_ONLY_line amirite?
        let node_line = self.node_line(node, line);
        let reveal = self.range_revealed(line, true);

        let layout = self.layout_atx_heading_line(node, node_line, reveal);
        let result = self.compute_layout_from(layout, width, row_height);
        self.show_wrap_layout(ui, top_left, &result);
        self.show_block_line_prefixes(ui, node, line, top_left, row_height);
        resp
    }
}

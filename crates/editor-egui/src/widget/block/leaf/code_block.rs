use comrak::nodes::{AstNode, NodeCodeBlock};
use editor_core::highlight::CodeStyle;
use editor_core::offset_types::{Grapheme, RangeExt as _};
use egui::{Pos2, Rect, Stroke, Ui, Vec2};

use crate::MdRender;
use crate::widget::utils::wrap_layout::{
    EmbedKind, FontFamily, Format, Fragment, FragmentContent, FragmentInset, Layout,
};

const MERMAID_TOGGLE_HEIGHT: f32 = 22.0;
const MERMAID_TOGGLE_INSET: f32 = 8.0;
const MERMAID_TOGGLE_PAD_X: f32 = 8.0;
const MERMAID_DIAGRAM_TOP_PAD: f32 = 34.0;

#[derive(Clone, Debug)]
pub(crate) struct MermaidToggle {
    pub(crate) node_range: (Grapheme, Grapheme),
    pub(crate) body_start: Grapheme,
    pub(crate) exit_offset: Grapheme,
    pub(crate) to_code: bool,
    pub(crate) label: String,
}

pub(crate) fn mermaid_toggle_salt(node_range: (Grapheme, Grapheme), to_code: bool) -> egui::Id {
    egui::Id::unique(("mermaid_toggle", node_range.0, to_code))
}

fn is_mermaid_fence(node_code_block: &NodeCodeBlock) -> bool {
    node_code_block.fenced
        && node_code_block
            .info
            .split_whitespace()
            .next()
            .is_some_and(|lang| lang.eq_ignore_ascii_case("mermaid"))
}

impl<'ast> MdRender {
    fn extract_mermaid_source(
        &self,
        node: &'ast AstNode<'ast>,
        node_code_block: &NodeCodeBlock,
    ) -> String {
        let first_line_idx = self.node_first_line_idx(node);
        let last_line_idx = self.node_last_line_idx(node);
        let mut out = String::new();
        for line_idx in first_line_idx..=last_line_idx {
            let line = self.bounds.source_lines[line_idx];
            let is_opening_fence = line_idx == first_line_idx;
            let is_closing_fence = !is_opening_fence
                && line_idx == last_line_idx
                && self.is_closing_fence(node, node_code_block, line);
            if is_opening_fence || is_closing_fence {
                continue;
            }
            if !out.is_empty() {
                out.push('\n');
            }
            let node_line = self.node_line(node, line);
            let code_line = self.code_line_range(node, node_code_block, node_line, false);
            out.push_str(&self.buffer[code_line]);
        }
        out
    }

    fn mermaid_offsets(
        &self,
        node: &'ast AstNode<'ast>,
        node_code_block: &NodeCodeBlock,
    ) -> (Grapheme, Grapheme) {
        let first_line_idx = self.node_first_line_idx(node);
        let last_line_idx = self.node_last_line_idx(node);
        let body_start = if first_line_idx < last_line_idx {
            let line = self.bounds.source_lines[first_line_idx + 1];
            let node_line = self.node_line(node, line);
            self.code_line_range(node, node_code_block, node_line, false)
                .start()
        } else {
            self.node_range(node).start()
        };
        let exit_offset = if last_line_idx + 1 < self.bounds.source_lines.len() {
            self.bounds.source_lines[last_line_idx + 1].start()
        } else if first_line_idx > 0 {
            self.bounds.source_lines[first_line_idx - 1].start()
        } else {
            self.bounds.source_lines[last_line_idx].end()
        };
        (body_start, exit_offset)
    }

    fn measure_mermaid_block(
        &self,
        node: &'ast AstNode<'ast>,
        node_code_block: &NodeCodeBlock,
    ) -> Option<(String, Vec2, bool)> {
        let node_range = self.node_range(node);
        if !is_mermaid_fence(node_code_block)
            || self.mermaid_force_code.contains(&node_range.0)
            || self.reveal_fenced_code_block(node, node_code_block)
        {
            return None;
        }
        let source = self.extract_mermaid_source(node, node_code_block);
        if source.trim().is_empty() {
            return None;
        }
        let dark_mode = self.theme.dark();
        let metrics = self.diagrams.measure(&source, dark_mode)?;
        if !metrics.width.is_finite()
            || !metrics.height.is_finite()
            || metrics.width <= 0.0
            || metrics.height <= 0.0
        {
            return None;
        }
        let max_width = (self.width(node) - 2. * self.layout.block_padding).max(1.0);
        let scale = if metrics.width > max_width {
            max_width / metrics.width
        } else {
            1.0
        };
        let size = Vec2::new(metrics.width * scale, metrics.height * scale);
        Some((source, size, dark_mode))
    }

    fn draw_mermaid_toggle(
        &mut self,
        ui: &Ui,
        node: &'ast AstNode<'ast>,
        node_code_block: &NodeCodeBlock,
        card_rect: Rect,
        to_code: bool,
    ) {
        let node_range = self.node_range(node);
        let (body_start, exit_offset) = self.mermaid_offsets(node, node_code_block);
        let label = crate::words::word(ui.ctx(), if to_code { "Code" } else { "Diagram" });
        let font = egui::FontId::proportional(11.5);
        let galley = ui
            .painter()
            .layout_no_wrap(label.to_owned(), font, self.theme.neutral_fg());
        let btn_w = (galley.size().x + 2.0 * MERMAID_TOGGLE_PAD_X).ceil();
        let btn_rect = Rect::from_min_size(
            Pos2::new(
                card_rect.max.x - MERMAID_TOGGLE_INSET - btn_w,
                card_rect.min.y + MERMAID_TOGGLE_INSET,
            ),
            Vec2::new(btn_w, MERMAID_TOGGLE_HEIGHT),
        );
        let salt = mermaid_toggle_salt(node_range, to_code);
        let hovered = self
            .interaction_base
            .and_then(|base| self.interaction_responses.get(&base.with(salt)))
            .is_some_and(egui::Response::hovered);
        let fill = if hovered {
            self.theme.muted()
        } else {
            self.theme.neutral_bg()
        };
        ui.painter()
            .rect_filled(btn_rect, egui::CornerRadius::same(4), fill);
        ui.painter().rect_stroke(
            btn_rect,
            egui::CornerRadius::same(4),
            Stroke::new(1.0, self.theme.border()),
            egui::epaint::StrokeKind::Inside,
        );
        let text_pos = Pos2::new(
            btn_rect.center().x - galley.size().x * 0.5,
            btn_rect.center().y - galley.size().y * 0.5,
        );
        ui.painter()
            .galley(text_pos, galley, self.theme.neutral_fg());
        self.mermaid_toggles.push(MermaidToggle {
            node_range,
            body_start,
            exit_offset,
            to_code,
            label: label.to_owned(),
        });
        self.fragments.push(Fragment {
            rect: btn_rect,
            content_inset: FragmentInset::default(),
            source_range: node_range,
            style_stack: Vec::new(),
            content: FragmentContent::Spacer,
            atomic: true,
            interaction: Some((salt, egui::Sense::click())),
            far: false,
            is_rtl_row: false,
        });
    }

    pub fn text_format_code_block(&self, parent: &AstNode<'_>) -> Format {
        let parent_text_format = self.text_format(parent);
        Format {
            family: FontFamily::Mono,
            ..parent_text_format
        }
    }

    pub fn height_code_block(
        &self,
        node: &'ast AstNode<'ast>,
        node_code_block: &NodeCodeBlock,
    ) -> f32 {
        if node_code_block.fenced {
            self.height_fenced_code_block(node, node_code_block)
        } else {
            self.height_indented_code_block(node, node_code_block, false)
        }
    }

    pub fn show_code_block(
        &mut self,
        ui: &mut Ui,
        node: &'ast AstNode<'ast>,
        top_left: Pos2,
        node_code_block: &NodeCodeBlock,
    ) {
        if node_code_block.fenced {
            self.show_fenced_code_block(ui, node, top_left, node_code_block);
        } else {
            self.show_indented_code_block(ui, node, top_left, node_code_block, false);
        }
    }

    pub fn height_fenced_code_block(
        &self,
        node: &'ast AstNode<'ast>,
        node_code_block: &NodeCodeBlock,
    ) -> f32 {
        if let Some((_source, size, _dark)) = self.measure_mermaid_block(node, node_code_block) {
            return MERMAID_DIAGRAM_TOP_PAD + size.y + self.layout.block_padding;
        }
        let width = self.width(node) - 2. * self.layout.block_padding;
        let row_height = self.layout.row_height;

        let mut result = self.layout.block_padding;
        result -= self.layout.row_spacing;

        let reveal = self.reveal_fenced_code_block(node, node_code_block);
        let first_line_idx = self.node_first_line_idx(node);
        let last_line_idx = self.node_last_line_idx(node);
        for line_idx in first_line_idx..=last_line_idx {
            let line = self.bounds.source_lines[line_idx];
            let node_line = self.node_line(node, line);

            let is_opening_fence = line_idx == first_line_idx;
            let is_closing_fence = !is_opening_fence
                && line_idx == last_line_idx
                && self.is_closing_fence(node, node_code_block, line);

            if is_opening_fence || is_closing_fence {
                if reveal {
                    result += self.layout.row_spacing;
                    let fence_layout = self.compute_section_layout_new(
                        node_line,
                        width,
                        row_height,
                        self.text_format_syntax(),
                    );
                    result += fence_layout.height;
                }
            } else {
                result += self.layout.row_spacing;
                result += self.height_code_block_line(node, node_code_block, line, false);
            }
        }

        result + self.layout.block_padding
    }

    pub fn show_fenced_code_block(
        &mut self,
        ui: &mut Ui,
        node: &'ast AstNode<'ast>,
        mut top_left: Pos2,
        node_code_block: &NodeCodeBlock,
    ) {
        if let Some((source, size, dark_mode)) = self.measure_mermaid_block(node, node_code_block) {
            let width = self.width(node);
            let height = MERMAID_DIAGRAM_TOP_PAD + size.y + self.layout.block_padding;
            let rect = Rect::from_min_size(top_left, Vec2::new(width, height));
            let theme = self.theme;
            self.block_bg_shapes.push(egui::Shape::rect_filled(
                rect,
                egui::CornerRadius::same(8),
                theme.muted(),
            ));
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(8),
                Stroke::new(1_f32, theme.border()),
                egui::epaint::StrokeKind::Inside,
            );

            let inner_width = (width - 2. * self.layout.block_padding).max(0.0);
            let diagram_x =
                top_left.x + self.layout.block_padding + ((inner_width - size.x) * 0.5).max(0.0);
            let diagram_y = top_left.y + MERMAID_DIAGRAM_TOP_PAD;
            let diagram_rect = Rect::from_min_size(Pos2::new(diagram_x, diagram_y), size);
            let diagram_ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(diagram_rect));
            self.diagrams
                .show(diagram_ui, &source, dark_mode, diagram_rect);

            let first_line = self.bounds.source_lines[self.node_first_line_idx(node)];
            self.show_block_line_prefixes(ui, node, first_line, top_left, height);

            let node_range = self.node_range(node);
            self.fragments.push(Fragment {
                rect,
                content_inset: FragmentInset::default(),
                source_range: node_range,
                style_stack: Vec::new(),
                content: FragmentContent::Embed {
                    url: source.clone(),
                    kind: EmbedKind::Diagram { dark_mode },
                },
                atomic: true,
                interaction: None,
                far: false,
                is_rtl_row: self.block_direction(node).is_rtl(),
            });
            self.bounds.wrap_lines.push(node_range);
            let first_line_text = source.lines().next().unwrap_or_default().trim();
            let diagram_word = crate::words::word(ui.ctx(), "Mermaid diagram");
            let label = if first_line_text.is_empty() {
                diagram_word.to_owned()
            } else {
                format!("{diagram_word}: {first_line_text}")
            };
            ui.ctx().accesskit_node_builder(
                ui.scope_id().with(("md_embed", node_range)),
                |access| {
                    access.set_role(egui::accesskit::Role::Image);
                    access.set_label(label);
                    access.set_bounds(egui::accesskit::Rect {
                        x0: rect.min.x.into(),
                        y0: rect.min.y.into(),
                        x1: rect.max.x.into(),
                        y1: rect.max.y.into(),
                    });
                },
            );
            if ui.ctx().os() != egui::os::OperatingSystem::IOS {
                let sel = self
                    .in_progress_selection
                    .unwrap_or(self.buffer.current.selection);
                if !sel.is_empty() && sel.contains_range(&node_range, true, true) {
                    let tint = self.theme.accent().gamma_multiply(0.35);
                    ui.painter()
                        .rect_filled(rect, egui::CornerRadius::same(8), tint);
                }
            }
            self.draw_mermaid_toggle(ui, node, node_code_block, rect, true);
            return;
        }
        let mut width = self.width(node);
        let height = self.height_fenced_code_block(node, node_code_block);
        let row_height = self.layout.row_height;

        let rect = Rect::from_min_size(top_left, Vec2::new(width, height));
        let theme = self.theme;
        // Paint the opaque fill beneath `selection_shape` so selected text
        // inside code blocks shows its highlight; keep the hairline border above.
        self.block_bg_shapes.push(egui::Shape::rect_filled(
            rect,
            egui::CornerRadius::same(8),
            theme.muted(),
        ));
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(8),
            Stroke::new(1_f32, theme.border()),
            egui::epaint::StrokeKind::Inside,
        );

        width -= 2. * self.layout.block_padding;
        // Container gutter columns sit at the code block's outer left (the
        // deepest container's content origin), not inside the padded box.
        let content_left = top_left.x;
        top_left.x += self.layout.block_padding;
        top_left.y += self.layout.block_padding;
        top_left.y -= self.layout.row_spacing; // makes spacing logic simpler

        let reveal = self.reveal_fenced_code_block(node, node_code_block);
        let first_line_idx = self.node_first_line_idx(node);
        let last_line_idx = self.node_last_line_idx(node);
        for line_idx in first_line_idx..=last_line_idx {
            let line = self.bounds.source_lines[line_idx];
            let node_line = self.node_line(node, line);

            let is_opening_fence = line_idx == first_line_idx;
            let is_closing_fence = !is_opening_fence
                && line_idx == last_line_idx
                && self.is_closing_fence(node, node_code_block, line);

            if is_opening_fence || is_closing_fence {
                if reveal {
                    top_left.y += self.layout.row_spacing;
                    let fence_layout = self.compute_section_layout_new(
                        node_line,
                        width,
                        row_height,
                        self.text_format_syntax(),
                    );
                    let h = fence_layout.height;
                    self.show_wrap_layout(ui, top_left, &fence_layout);
                    self.show_block_line_prefixes(
                        ui,
                        node,
                        line,
                        Pos2::new(content_left, top_left.y),
                        row_height,
                    );
                    top_left.y += h;
                }
            } else {
                top_left.y += self.layout.row_spacing;
                self.show_code_block_line(ui, node, top_left, node_code_block, line, false);
                self.show_block_line_prefixes(
                    ui,
                    node,
                    line,
                    Pos2::new(content_left, top_left.y),
                    row_height,
                );
                top_left.y += self.height_code_block_line(node, node_code_block, line, false);
            }
        }
        if is_mermaid_fence(node_code_block)
            && !self
                .extract_mermaid_source(node, node_code_block)
                .trim()
                .is_empty()
        {
            self.draw_mermaid_toggle(ui, node, node_code_block, rect, false);
        }
    }

    pub fn height_indented_code_block(
        &self,
        node: &'ast AstNode<'ast>,
        node_code_block: &NodeCodeBlock,
        synthetic: bool,
    ) -> f32 {
        let mut result = 0.;
        let width = self.width(node) - 2. * self.layout.block_padding;
        let row_height = self.layout.row_height;

        let reveal = self.reveal_indented_code_block(node, synthetic);
        let first_line_idx = self.node_first_line_idx(node);
        let last_line_idx = self.node_last_line_idx(node);
        for line_idx in first_line_idx..=last_line_idx {
            let line = self.bounds.source_lines[line_idx];

            if reveal {
                let node_line = self.node_line(node, line);
                let l = self.compute_section_layout_new(
                    node_line,
                    width,
                    row_height,
                    self.text_format_syntax(),
                );
                result += l.height;
            } else {
                result += self.height_code_block_line(node, node_code_block, line, synthetic);
            }

            if line_idx != last_line_idx {
                result += self.layout.row_spacing;
            }
        }

        result + 2. * self.layout.block_padding
    }

    // indented code blocks don't have an info string; the `info` parameter is
    // just used for syntax highlighting when rendering unsupported node types
    // like html blocks as code
    pub fn show_indented_code_block(
        &mut self,
        ui: &mut Ui,
        node: &'ast AstNode<'ast>,
        mut top_left: Pos2,
        node_code_block: &NodeCodeBlock,
        synthetic: bool,
    ) {
        let width = self.width(node);
        let inner_width = width - 2. * self.layout.block_padding;
        let row_height = self.layout.row_height;
        let height = self.height_indented_code_block(node, node_code_block, synthetic);

        let rect = Rect::from_min_size(top_left, Vec2::new(width, height));
        let theme = self.theme;
        // Paint the opaque fill beneath `selection_shape` so selected text
        // inside code blocks shows its highlight; keep the hairline border above.
        self.block_bg_shapes.push(egui::Shape::rect_filled(
            rect,
            egui::CornerRadius::same(8),
            theme.muted(),
        ));
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(8),
            Stroke::new(1_f32, theme.border()),
            egui::epaint::StrokeKind::Inside,
        );

        // Container gutter columns sit at the code block's outer left (the
        // deepest container's content origin), not inside the padded box.
        let content_left = top_left.x;
        top_left.x += self.layout.block_padding;
        top_left.y += self.layout.block_padding;

        let reveal = self.reveal_indented_code_block(node, synthetic);
        let first_line_idx = self.node_first_line_idx(node);
        let last_line_idx = self.node_last_line_idx(node);
        for line_idx in first_line_idx..=last_line_idx {
            let line = self.bounds.source_lines[line_idx];

            if reveal {
                let node_line = self.node_line(node, line);
                let l = self.compute_section_layout_new(
                    node_line,
                    inner_width,
                    row_height,
                    self.text_format_syntax(),
                );
                let h = l.height;
                self.show_wrap_layout(ui, top_left, &l);
                self.show_block_line_prefixes(
                    ui,
                    node,
                    line,
                    Pos2::new(content_left, top_left.y),
                    row_height,
                );
                top_left.y += h;
            } else {
                self.show_code_block_line(ui, node, top_left, node_code_block, line, synthetic);
                self.show_block_line_prefixes(
                    ui,
                    node,
                    line,
                    Pos2::new(content_left, top_left.y),
                    row_height,
                );
                top_left.y += self.height_code_block_line(node, node_code_block, line, synthetic);
            }

            top_left.y += self.layout.row_spacing;
        }
    }

    /// Build a `Layout` for one code-block line in the code format, with
    /// the pieces the block's language highlights in their colors when
    /// `colors` asks. Colors leave sizes alone, so heights skip them.
    fn layout_code_block_line(
        &self,
        node: &'ast AstNode<'ast>,
        node_code_block: &NodeCodeBlock,
        line: (Grapheme, Grapheme),
        synthetic: bool,
        colors: bool,
    ) -> Layout {
        let node_line = self.node_line(node, line);
        let code_line = self.code_line_range(node, node_code_block, node_line, synthetic);
        let mut layout = Layout::new(code_line);
        if code_line.is_empty() {
            return layout;
        }
        let format = self.text_format(node);
        let highlights = if synthetic || !colors {
            Vec::new()
        } else {
            self.code_block_highlights(node, node_code_block)
        };
        let mut from = code_line.start();
        for (range, style) in highlights
            .into_iter()
            .filter(|(range, _)| range.intersects(&code_line, false))
        {
            let range = range.trim(&code_line);
            if from < range.start() {
                let plain = (from, range.start());
                layout.push_source(plain, &self.buffer[plain], format.clone());
            }
            let styled = Format {
                color: self.code_color(style),
                ..format.clone()
            };
            layout.push_source(range, &self.buffer[range], styled);
            from = range.end();
        }
        if from < code_line.end() {
            let plain = (from, code_line.end());
            layout.push_source(plain, &self.buffer[plain], format);
        }
        layout
    }

    /// The color highlighted code of `style` draws in, kept readable on
    /// the note's background.
    fn code_color(&self, style: CodeStyle) -> egui::Color32 {
        let theme = self.theme;
        let fg = theme.fg();
        let color = match style {
            CodeStyle::Keyword => fg.magenta,
            CodeStyle::Function => fg.blue,
            CodeStyle::Type => fg.cyan,
            CodeStyle::String => fg.green,
            CodeStyle::Number => fg.yellow,
            CodeStyle::Comment => theme.neutral_fg_secondary(),
        };
        let background = self.theme.muted();
        crate::palette::ensure_normal_text_contrast(color, background)
    }

    fn height_code_block_line(
        &self,
        node: &'ast AstNode<'ast>,
        node_code_block: &NodeCodeBlock,
        line: (Grapheme, Grapheme),
        synthetic: bool,
    ) -> f32 {
        let width = self.width(node) - 2. * self.layout.block_padding;
        let layout = self.layout_code_block_line(node, node_code_block, line, synthetic, false);
        self.compute_layout_from(layout, width, self.layout.row_height)
            .height
    }

    fn show_code_block_line(
        &mut self,
        ui: &mut Ui,
        node: &'ast AstNode<'ast>,
        top_left: Pos2,
        node_code_block: &NodeCodeBlock,
        line: (Grapheme, Grapheme),
        synthetic: bool,
    ) {
        let width = self.width(node) - 2. * self.layout.block_padding;
        let layout = self.layout_code_block_line(node, node_code_block, line, synthetic, true);
        let result = self.compute_layout_from(layout, width, self.layout.row_height);
        self.show_wrap_layout(ui, top_left, &result);
    }

    // "The closing code fence may be indented up to three spaces, and may be
    // followed only by spaces, which are ignored."
    // https://github.github.com/gfm/#fenced-code-blocks
}

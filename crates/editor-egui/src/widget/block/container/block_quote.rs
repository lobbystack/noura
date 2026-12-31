use comrak::nodes::AstNode;
use editor_core::offset_types::RangeIterExt as _;
use egui::{Pos2, Rect, Stroke, Ui, Vec2};

use crate::MdRender;
use crate::widget::utils::wrap_layout::Format;

impl<'ast> MdRender {
    pub fn text_format_block_quote(&self, parent: &AstNode<'_>) -> Format {
        let parent_text_format = self.text_format(parent);
        Format {
            color: self.theme.neutral_fg_secondary(),
            ..parent_text_format
        }
    }

    pub fn height_block_quote(&self, node: &'ast AstNode<'ast>) -> f32 {
        let mut result = 0.;
        let width = self.width(node);
        let row_height = self.layout.row_height;

        let first_line_idx = self.node_first_line_idx(node);
        let any_children = node.children().next().is_some();
        if any_children {
            result += self.block_children_height(node)
        } else {
            for line_idx in self.node_lines(node).iter() {
                let line = self.bounds.source_lines[line_idx];
                let line_content = self.line_content(node, line);

                if line_idx != first_line_idx {
                    result += self.layout.block_spacing;
                }
                let l = self.compute_section_layout_new(
                    line_content,
                    width,
                    row_height,
                    self.text_format_syntax(),
                );
                result += l.height;
            }
        }

        result
    }

    pub fn show_block_quote(&mut self, ui: &mut Ui, node: &'ast AstNode<'ast>, mut top_left: Pos2) {
        let height = self.height(node);
        let dir = self.block_direction(node);
        let rtl = dir.is_rtl();
        let outer_width = self.width(node);
        let inner_width = (outer_width - self.layout.indent).max(0.0);
        let annotation_size = Vec2 {
            x: self.layout.indent,
            y: height,
        };
        let annotation_origin = if rtl {
            Pos2::new(top_left.x + inner_width, top_left.y)
        } else {
            top_left
        };
        let annotation_space = Rect::from_min_size(annotation_origin, annotation_size);

        // when revealed, the raw `>` prefix occupies this column instead
        if !self.reveal(node) {
            let color = match self.callout(node) {
                Some(callout) => {
                    // A callout draws on a tint of its color.
                    let color = self.callout_color(callout.family());
                    let tint = Rect::from_min_size(top_left, Vec2::new(outer_width, height));
                    self.block_bg_shapes.push(egui::Shape::rect_filled(
                        tint,
                        egui::CornerRadius::same(6),
                        color.gamma_multiply(0.08),
                    ));
                    color
                }
                None => self.theme.neutral_bg_tertiary(),
            };
            ui.painter().vline(
                annotation_space.center().x,
                annotation_space.y_range(),
                Stroke::new(3_f32, color),
            );
        }

        if !rtl {
            top_left.x += annotation_space.width();
        }
        let width = outer_width;
        let row_height = self.layout.row_height;

        let first_line_idx = self.node_first_line_idx(node);
        let any_children = node.children().next().is_some();
        if any_children {
            self.show_block_children(ui, node, top_left);
        } else {
            for line_idx in self.node_lines(node).iter() {
                let line = self.bounds.source_lines[line_idx];
                let line_content = self.line_content(node, line);

                if line_idx != first_line_idx {
                    top_left.y += self.layout.block_spacing;
                }

                let mut layout = crate::widget::utils::wrap_layout::Layout::new(line_content);
                layout.set_direction(dir);
                layout.push_source(
                    line_content,
                    &self.buffer[line_content],
                    self.text_format_syntax(),
                );
                let result = self.compute_layout_from(layout, width, row_height);
                let h = result.height;
                self.show_wrap_layout(ui, top_left, &result);
                self.show_block_line_prefixes(ui, node, line, top_left, row_height);
                top_left.y += h;
            }
        }
    }
}

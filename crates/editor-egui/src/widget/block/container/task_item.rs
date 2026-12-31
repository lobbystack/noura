use comrak::nodes::{AstNode, NodeTaskItem};
use egui::{CursorIcon, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};

use crate::TouchTarget;
use crate::{Event, MdRender};

impl<'ast> MdRender {
    pub fn height_task_item(&self, node: &'ast AstNode<'ast>) -> f32 {
        self.height_item(node)
    }

    pub fn show_task_item(
        &mut self,
        ui: &mut Ui,
        node: &'ast AstNode<'ast>,
        top_left: Pos2,
        node_task_item: &NodeTaskItem,
    ) {
        let theme = self.theme;
        let maybe_check = node_task_item.symbol;
        let checked = maybe_check.is_some();

        let first_line = self.node_first_line(node);
        let row_height = self.node_line_row_height(node, first_line);
        // Inflated when an image sits on the first row, so the
        // checkbox centers on the visual row.
        let annotation_row_height = self
            .first_content_row_height_inflated(node)
            .unwrap_or(row_height);

        let dir = self.block_direction(node);
        let rtl = dir.is_rtl();
        let content_width = (self.width(node) - self.layout.indent).max(0.0);
        let annotation_size = Vec2 {
            x: self.layout.indent,
            y: annotation_row_height,
        };
        let annotation_origin = if rtl {
            Pos2::new(top_left.x + content_width, top_left.y)
        } else {
            top_left
        };
        let annotation_space = Rect::from_min_size(annotation_origin, annotation_size);
        let content_top_left = if rtl {
            top_left
        } else {
            top_left + self.layout.indent * Vec2::X
        };
        // when revealed, the raw `- [ ]` marker occupies this column instead
        if !self.reveal_line(node, first_line) {
            let mut checkbox_space = Rect::from_center_size(
                annotation_space.center(),
                Vec2::splat(annotation_space.size().min_elem()),
            );
            let border_radius = egui::CornerRadius::same(4);

            let checkbox_id = ui.scope_id().with(self.node_range(node));

            // allocate a slightly larger clickable space that makes the checkbox
            // easier to tap without overflowing the annotation space horizontally
            // or overlapping with another row vertically.
            let extra_width = (annotation_space.width() - checkbox_space.width()) / 2.;
            let extra_height = self.layout.row_spacing / 2.;
            let clickable_space = checkbox_space.expand(extra_width.min(extra_height));

            // On touch the checkbox still toggles (click) but doesn't drag —
            // reorder is the body's long-press (see `detect_touch_reorder`).
            let sense = if self.readonly {
                Sense::hover()
            } else if self.touch_mode {
                Sense::click()
            } else {
                Sense::click_and_drag()
            };
            let checkbox_response =
            // ui.scope_id().with() instead of Id::unique() so two views of the same document
            // get distinct checkbox IDs
            ui.interact(clickable_space, checkbox_id, sense);
            let toggle = Event::ToggleTask {
                node: self.node_range(node),
            };
            if checkbox_response.clicked() {
                self.render_events.push(toggle.clone());
            }
            if checkbox_response.hovered() && !self.readonly {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                checkbox_space = checkbox_space.expand(0.5);
            }
            if !self.readonly {
                // A finger's target: the gutter beside the box and the row's
                // height, stopping short of the item's text.
                let target = Rect::from_min_max(
                    clickable_space.min - Vec2::new(11.0, 4.0),
                    clickable_space.max + Vec2::new(4.0, 4.0),
                );
                self.touch_targets.push((target, TouchTarget::Tap(toggle)));
            }
            // Click toggles; drag starts a reorder (`click_and_drag`
            // above distinguishes the two).
            self.handle_item_drag_resp(ui, node, &checkbox_response);

            let anim_secs = if ui.ctx().global_style().animation_time <= 0.0 {
                0.0
            } else {
                0.2
            };
            let how_on = ui.ctx().animate_value_with_time(
                checkbox_id.with("animation"),
                if checked { 1.0 } else { 0.0 },
                anim_secs,
            );

            let brand = theme.accent();

            // draw rect background for checkbox
            ui.painter().rect(
                checkbox_space.shrink(2. * how_on), // anticipation for the main animation
                border_radius,
                theme.accent_soft(),
                Stroke::new(1.0_f32, brand),
                StrokeKind::Inside,
            );

            // animate filled in rect for checked state
            ui.painter().rect_filled(
                checkbox_space.expand2(checkbox_space.size() * how_on - checkbox_space.size()),
                border_radius,
                brand,
            );

            // draw check
            let check_space = checkbox_space.shrink(4.5);
            ui.painter().add(Shape::line(
                vec![
                    egui::pos2(check_space.left(), check_space.center().y),
                    egui::pos2(
                        check_space.center().x - check_space.width() / 7.0,
                        check_space.bottom(),
                    ),
                    egui::pos2(check_space.right(), check_space.top()),
                ],
                Stroke::new(
                    2_f32,
                    crate::palette::contrast_ink(brand).linear_multiply(how_on),
                ),
            ));
        }

        let any_children = node.children().next().is_some();
        if any_children {
            self.show_block_children(ui, node, content_top_left);
        } else {
            let line = self.node_first_line(node);
            let line_content = self.line_content(node, line);
            let mut layout = crate::widget::utils::wrap_layout::Layout::new(line_content);
            layout.set_direction(dir);
            layout.push_source(
                line_content,
                &self.buffer[line_content],
                self.text_format_document(),
            );
            let result = self.compute_layout_from(layout, content_width, self.layout.row_height);
            self.show_wrap_layout(ui, content_top_left, &result);
            self.show_block_line_prefixes(ui, node, line, content_top_left, row_height);
        }
    }
}

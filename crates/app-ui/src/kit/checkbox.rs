//! Checkboxes and radio buttons for multi-select, tasks, and form choices.
//! Kept strictly separate from [`super::Switch`] (used for Settings on/off).

use egui::{
    Align2, Color32, CornerRadius, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui,
    WidgetInfo, accesskit::Role, pos2, vec2,
};

use crate::{
    common, icons,
    theme::{BODY_SIZE, HAIRLINE, Palette, ROW_HEIGHT, Weight, contrast_ink, font, pill, spacing},
};

/// The side length of a [`Checkbox`] square or [`Radio`] circle.
pub(crate) const CHECKBOX_SIZE: f32 = 16.0;

/// A 16 px rounded-square checkbox with label.
pub(crate) struct Checkbox<'a> {
    checked: &'a mut bool,
    label: &'a str,
    enabled: bool,
    color: Option<Color32>,
}

impl<'a> Checkbox<'a> {
    pub(crate) fn new(checked: &'a mut bool, label: &'a str) -> Self {
        Self {
            checked,
            label,
            enabled: true,
            color: None,
        }
    }

    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub(crate) fn color(mut self, color: Option<Color32>) -> Self {
        self.color = color;
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let palette = Palette::of(ui.ctx());
        let gap = spacing(ui.ctx()).gap_icon;
        let enabled = self.enabled && ui.is_enabled();
        let galley = ui.painter().layout_no_wrap(
            self.label.to_owned(),
            font(ui.ctx(), BODY_SIZE, Weight::Regular),
            palette.foreground,
        );
        let width = (CHECKBOX_SIZE + gap + galley.size().x).min(ui.available_width());
        let height = ROW_HEIGHT.max(galley.size().y);
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), sense);
        if response.clicked() {
            *self.checked = !*self.checked;
            response.mark_changed();
        }
        response.widget_info(|| {
            WidgetInfo::selected(Role::CheckBox, enabled, *self.checked, self.label)
        });
        if ui.is_rect_visible(rect) {
            let box_rect = Rect::from_center_size(
                pos2(rect.left() + CHECKBOX_SIZE / 2.0, rect.center().y),
                vec2(CHECKBOX_SIZE, CHECKBOX_SIZE),
            );
            paint_checkbox_box(
                ui,
                box_rect,
                &response,
                *self.checked,
                self.color,
                enabled,
                &palette,
            );
            let at = Align2::LEFT_CENTER
                .anchor_size(pos2(box_rect.right() + gap, rect.center().y), galley.size());
            let ink = if enabled {
                palette.foreground
            } else {
                palette.foreground.gamma_multiply(0.5)
            };
            ui.painter().galley(at.min, galley, ink);
        }
        response
    }
}

/// Convenience helper for an enabled checkbox.
pub(crate) fn checkbox(ui: &mut Ui, checked: &mut bool, label: &str) -> Response {
    Checkbox::new(checked, label).show(ui)
}

/// Paint a 16 px checkbox square with 4 px corners, matching Noura's form
/// and task list controls.
pub(crate) fn paint_checkbox_box(
    ui: &Ui,
    box_rect: Rect,
    response: &Response,
    checked: bool,
    color: Option<Color32>,
    enabled: bool,
    palette: &Palette,
) {
    let painter = ui.painter();
    let corner = CornerRadius::same(4);
    let pressed = enabled && response.is_pointer_button_down_on();
    let hovered = enabled && response.hovered();
    if response.has_focus() {
        common::focus_ring(painter, box_rect, corner, palette);
    }
    let fade = |c: Color32| {
        if enabled { c } else { c.gamma_multiply(0.5) }
    };
    if checked {
        let base = color.unwrap_or(palette.brand);
        let fill = if pressed {
            common::mix(base, Color32::BLACK, 0.16)
        } else if hovered {
            common::mix(base, Color32::WHITE, 0.12)
        } else {
            base
        };
        painter.rect_filled(box_rect, corner, fade(fill));
        let points = vec![
            box_rect.left_center() + vec2(3.5, 0.0),
            box_rect.center_bottom() + vec2(-1.0, -4.0),
            box_rect.right_top() + vec2(-3.5, 4.0),
        ];
        let mark = if color.is_some() {
            contrast_ink(fill)
        } else {
            palette.primary_foreground
        };
        painter.add(Shape::line(points, Stroke::new(1.6, fade(mark))));
    } else {
        let fill = if pressed {
            palette.control_hover
        } else if hovered {
            palette.accent
        } else {
            palette.control
        };
        let stroke = match color {
            Some(color) => color,
            None if pressed || hovered => palette.brand,
            None => palette.box_edge,
        };
        let stroke_width = if pressed || hovered { 1.5 } else { HAIRLINE };
        painter.rect(
            box_rect,
            corner,
            fade(fill),
            Stroke::new(stroke_width, fade(stroke)),
            StrokeKind::Inside,
        );
    }
}

/// A 16 px circular radio button with label, or a standalone 28 px check
/// circle (`compact_mark`) used in selection tables such as speech models.
pub(crate) struct Radio<'a> {
    selected: bool,
    label: &'a str,
    enabled: bool,
    mark_only: bool,
    slot_size: f32,
}

impl<'a> Radio<'a> {
    pub(crate) fn new(selected: bool, label: &'a str) -> Self {
        Self {
            selected,
            label,
            enabled: true,
            mark_only: false,
            slot_size: CHECKBOX_SIZE,
        }
    }

    /// Render only the circular mark inside a square hit target of `slot_size`,
    /// keeping `label` as its accessible name.
    pub(crate) fn mark_only(mut self, slot_size: f32) -> Self {
        self.mark_only = true;
        self.slot_size = slot_size;
        self
    }

    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let palette = Palette::of(ui.ctx());
        let enabled = self.enabled && ui.is_enabled();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        if self.mark_only {
            let (rect, response) =
                ui.allocate_exact_size(vec2(self.slot_size, self.slot_size), sense);
            response.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, enabled, self.selected, self.label)
            });
            if ui.is_rect_visible(rect) {
                let painter = ui.painter();
                let pressed = enabled && response.is_pointer_button_down_on();
                let circle = Rect::from_center_size(rect.center(), vec2(18.0, 18.0));
                let circle = if pressed { circle.shrink(0.5) } else { circle };
                if self.selected {
                    let fill = if pressed {
                        palette.primary.gamma_multiply(0.78)
                    } else {
                        palette.primary
                    };
                    painter.circle_filled(circle.center(), circle.width() / 2.0, fill);
                    let check = circle.shrink(4.0);
                    icons::paint(
                        painter,
                        icons::CHECK,
                        check,
                        palette.primary_foreground,
                        false,
                    );
                } else {
                    let color = if pressed {
                        palette.foreground
                    } else if response.hovered() {
                        palette.muted_foreground
                    } else {
                        palette.input
                    };
                    painter.circle_stroke(
                        circle.center(),
                        (circle.width() - 1.0) / 2.0,
                        Stroke::new(1.5, color),
                    );
                }
                if response.has_focus() {
                    common::focus_ring(painter, circle, pill(), &palette);
                }
            }
            return response;
        }
        let gap = spacing(ui.ctx()).gap_icon;
        let galley = ui.painter().layout_no_wrap(
            self.label.to_owned(),
            font(ui.ctx(), BODY_SIZE, Weight::Regular),
            palette.foreground,
        );
        let width = (CHECKBOX_SIZE + gap + galley.size().x).min(ui.available_width());
        let height = ROW_HEIGHT.max(galley.size().y);
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
        response.widget_info(|| {
            WidgetInfo::selected(Role::RadioButton, enabled, self.selected, self.label)
        });
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let center = pos2(rect.left() + CHECKBOX_SIZE / 2.0, rect.center().y);
            let circle = Rect::from_center_size(center, vec2(CHECKBOX_SIZE, CHECKBOX_SIZE));
            let pressed = enabled && response.is_pointer_button_down_on();
            let hovered = enabled && response.hovered();
            if response.has_focus() {
                common::focus_ring(painter, circle, pill(), &palette);
            }
            if self.selected {
                let fill = if pressed {
                    common::mix(palette.brand, Color32::BLACK, 0.16)
                } else if hovered {
                    common::mix(palette.brand, Color32::WHITE, 0.12)
                } else {
                    palette.brand
                };
                painter.circle_filled(center, CHECKBOX_SIZE / 2.0, fill);
                painter.circle_filled(center, 3.0, contrast_ink(fill));
            } else {
                let fill = if pressed {
                    palette.control_hover
                } else if hovered {
                    palette.accent
                } else {
                    palette.control
                };
                let stroke_color = if pressed || hovered {
                    palette.brand
                } else {
                    palette.box_edge
                };
                let stroke_width = if pressed || hovered { 1.5 } else { HAIRLINE };
                painter.circle(
                    center,
                    CHECKBOX_SIZE / 2.0 - stroke_width / 2.0,
                    fill,
                    Stroke::new(stroke_width, stroke_color),
                );
            }
            let at = Align2::LEFT_CENTER
                .anchor_size(pos2(circle.right() + gap, rect.center().y), galley.size());
            let ink = if enabled {
                palette.foreground
            } else {
                palette.foreground.gamma_multiply(0.5)
            };
            painter.galley(at.min, galley, ink);
        }
        response
    }
}

/// Convenience helper for a labeled radio button.
pub(crate) fn radio(ui: &mut Ui, selected: bool, label: &str) -> Response {
    Radio::new(selected, label).show(ui)
}

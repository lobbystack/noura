//! Settings on/off toggle switch. Kept strictly separate from [`super::Checkbox`]
//! and [`super::Radio`].

use egui::{
    Align, Color32, Layout, Rect, Response, Sense, Ui, WidgetInfo, accesskit::Role, pos2, vec2,
};

use crate::{
    common,
    icons::{self, Icon},
    theme::{ICON_SMALL, Palette, ROW_HEIGHT, SPACE_4, SPACE_16, pill, prefers_reduced_motion},
};

/// The size of a [`Switch`] track.
pub(crate) const SWITCH: egui::Vec2 = vec2(32.0, 20.0);

/// Track color when a [`Switch`] is off, maintaining 3:1 contrast against cards.
pub(crate) fn switch_off(palette: &Palette) -> Color32 {
    palette.box_edge
}

/// A 32 x 20 sliding toggle switch for Settings on/off states.
pub(crate) struct Switch<'a> {
    on: &'a mut bool,
    label: &'a str,
    enabled: bool,
}

impl<'a> Switch<'a> {
    pub(crate) fn new(on: &'a mut bool, label: &'a str) -> Self {
        Self {
            on,
            label,
            enabled: true,
        }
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
        let (rect, mut response) = ui.allocate_exact_size(SWITCH, sense);
        if response.clicked() {
            *self.on = !*self.on;
            response.mark_changed();
        }
        let checked = *self.on;
        response.widget_info(|| WidgetInfo::selected(Role::Switch, enabled, checked, self.label));
        paint_switch(ui, rect, &response, checked, enabled);
        if response.has_focus() {
            common::focus_ring(ui.painter(), rect, pill(), &palette);
        }
        response
    }
}

/// Render a 32 x 20 toggle switch named `label`.
pub(crate) fn switch(ui: &mut Ui, on: &mut bool, label: &str, enabled: bool) -> Response {
    Switch::new(on, label).enabled(enabled).show(ui)
}

/// Paint a [`Switch`] track and thumb inside `rect` for `response`.
pub(crate) fn paint_switch(ui: &Ui, rect: Rect, response: &Response, on: bool, enabled: bool) {
    let palette = Palette::of(ui.ctx());
    let dark = ui.visuals().dark_mode;
    if !ui.is_rect_visible(rect) {
        return;
    }
    let pressed = enabled && response.is_pointer_button_down_on();
    let how_on = if prefers_reduced_motion(ui.ctx()) {
        f32::from(on)
    } else {
        ui.ctx().animate_bool_responsive(response.id, on)
    };
    let painter = ui.painter();
    let base_track = common::mix(switch_off(&palette), palette.brand, how_on);
    let track = if pressed {
        common::mix(base_track, palette.foreground, 0.08)
    } else {
        base_track
    };
    let fade = |color: Color32| {
        if enabled {
            color
        } else {
            color.gamma_multiply(0.5)
        }
    };
    let paint_rect = if pressed { rect.shrink(0.5) } else { rect };
    painter.rect_filled(paint_rect, pill(), fade(track));
    let inner = paint_rect.shrink(2.0);
    let thumb_radius = if pressed { 7.5 } else { 8.0 };
    let x = egui::lerp(
        inner.left() + thumb_radius..=inner.right() - thumb_radius,
        how_on,
    );
    let center = pos2(x, inner.center().y);
    painter.circle_filled(
        center + vec2(0.0, 1.0),
        thumb_radius,
        fade(Color32::from_black_alpha(if dark { 64 } else { 28 })),
    );
    painter.circle_filled(center, thumb_radius, fade(Color32::WHITE));
}

/// A Settings row with a label, optional detail, optional alert, and a
/// right-aligned [`Switch`].
pub(crate) fn switch_row(
    ui: &mut Ui,
    title: &str,
    detail: Option<&str>,
    on: &mut bool,
    enabled: bool,
    problem: Option<&str>,
) -> bool {
    let mut changed = false;
    common::centered_row(ui, ROW_HEIGHT, |ui| {
        let width = (ui.available_width() - SWITCH.x - SPACE_16).max(0.0);
        common::row_text(ui, width, |ui| {
            ui.spacing_mut().item_spacing.y = SPACE_4;
            super::row_label(ui, title);
            if let Some(detail) = detail {
                super::description(ui, detail);
            }
            if let Some(problem) = problem {
                let palette = Palette::of(ui.ctx());
                let builder = egui::UiBuilder::new().accessibility_role(Role::Alert);
                common::NodeBounds::bounded_scope(ui, builder, |ui| {
                    ui.label(
                        egui::RichText::new(common::message(ui.ctx(), problem))
                            .color(palette.destructive),
                    );
                });
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            changed = switch(ui, on, title, enabled).changed();
        });
    });
    changed
}

/// A single-line Settings row with a leading icon, label, and right-aligned
/// [`Switch`].
pub(crate) fn switch_icon_row(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    on: &mut bool,
    enabled: bool,
) -> bool {
    let palette = Palette::of(ui.ctx());
    let mut changed = false;
    common::centered_row(ui, ROW_HEIGHT, |ui| {
        let icon_rect = ui
            .allocate_exact_size(vec2(ICON_SMALL, ICON_SMALL), Sense::hover())
            .0;
        icons::paint(
            ui.painter(),
            icon,
            icon_rect,
            palette.muted_foreground,
            false,
        );
        ui.add_space(SPACE_4);
        super::row_label(ui, label);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            changed = switch(ui, on, label, enabled).changed();
        });
    });
    changed
}

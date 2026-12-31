//! Empty state primitives for centered pages and compact in-card lists.

use egui::{Align, Layout, RichText, Ui, vec2};

use crate::{
    icons::Icon,
    theme::{
        BODY_SIZE, Palette, SPACE_0, SPACE_4, SPACE_8, SPACE_12, SPACE_16, SPACE_48, TITLE_SIZE,
        Weight, font, margin_xy,
    },
};

/// A short title with an optional one-line next action and optional controls.
pub(crate) struct EmptyState<'a> {
    title: &'a str,
    description: Option<&'a str>,
    _icon: Option<Icon>,
}

impl<'a> EmptyState<'a> {
    pub(crate) fn new(title: &'a str) -> Self {
        Self {
            title,
            description: None,
            _icon: None,
        }
    }

    pub(crate) fn description(mut self, text: &'a str) -> Self {
        self.description = Some(text);
        self
    }

    pub(crate) fn icon(mut self, icon: Option<Icon>) -> Self {
        self._icon = icon;
        self
    }

    /// Render centered in the remaining page space.
    pub(crate) fn show(self, ui: &mut Ui) {
        self.show_with(ui, None::<fn(&mut Ui)>);
    }

    /// Render centered in the remaining page space with controls under the copy.
    pub(crate) fn show_with(self, ui: &mut Ui, controls: Option<impl FnOnce(&mut Ui)>) {
        let palette = Palette::of(ui.ctx());
        let remaining = (ui.clip_rect().bottom() - ui.cursor().top()).max(SPACE_0);
        let content_height =
            24.0 + if self.description.is_some() {
                36.0
            } else {
                0.0
            } + if controls.is_some() { 40.0 } else { 0.0 };
        let top = ((remaining - content_height) * 0.42).max(SPACE_48);
        let available = ui.available_width().max(SPACE_0);
        let max_text_width = available.min(384.0);
        let left_pad = ((available - max_text_width) * 0.5).max(SPACE_0);
        ui.vertical(|ui| {
            ui.set_width(available);
            ui.add_space(top);
            ui.spacing_mut().item_spacing.y = SPACE_8;
            // kit-ok: horizontal centering spacer for page empty state
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_0;
                ui.add_space(left_pad);
                ui.allocate_ui_with_layout(
                    vec2(max_text_width, SPACE_0),
                    Layout::top_down(Align::Center),
                    |ui| {
                        ui.set_max_width(max_text_width);
                        ui.add(
                            egui::Label::new(RichText::new(self.title).font(font(
                                ui.ctx(),
                                TITLE_SIZE,
                                Weight::Semibold,
                            )))
                            .wrap(),
                        );
                        if let Some(text) = self.description {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(text)
                                        .size(BODY_SIZE)
                                        .color(palette.muted_foreground),
                                )
                                .wrap(),
                            );
                        }
                        if let Some(controls) = controls {
                            ui.add_space(SPACE_8);
                            controls(ui);
                        }
                    },
                );
            });
            ui.add_space(SPACE_48);
        });
    }

    /// Render left-aligned inside a card row with 16 x 12 px padding.
    pub(crate) fn compact(self, ui: &mut Ui) {
        egui::Frame::new()
            .inner_margin(margin_xy(SPACE_16, SPACE_12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = SPACE_4;
                super::row_label(ui, self.title);
                if let Some(text) = self.description {
                    super::description(ui, text);
                }
            });
    }
}

/// Centered empty state helper.
pub(crate) fn empty_state(ui: &mut Ui, icon: Option<Icon>, title: &str, text: Option<&str>) {
    let mut state = EmptyState::new(title).icon(icon);
    if let Some(text) = text {
        state = state.description(text);
    }
    state.show(ui);
}

/// Centered empty state with optional controls under the copy.
pub(crate) fn empty_state_with(
    ui: &mut Ui,
    icon: Option<Icon>,
    title: &str,
    text: Option<&str>,
    controls: Option<impl FnOnce(&mut Ui)>,
) {
    let mut state = EmptyState::new(title).icon(icon);
    if let Some(text) = text {
        state = state.description(text);
    }
    state.show_with(ui, controls);
}

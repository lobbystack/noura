//! What the kernel draws for web search: the Web search switch in
//! Settings, on until you turn it off.

use app_core::App;
use egui::{Ui, UiBuilder, accesskit::Role};

use crate::theme::SPACE_4;
use crate::{
    ai::alert,
    common::{self, NodeBounds, field_label, switch},
};

/// What the Web search section remembers between frames.
#[derive(Default)]
pub(crate) struct WebSettingsView {
    /// Why the last change didn't go in.
    problem: Option<String>,
}

/// The Web search section of Settings.
pub(crate) fn settings(ui: &mut Ui, app: &mut App, view: &mut WebSettingsView) {
    let lang = app.lang();
    if let Some(problem) = app.web_search_problem() {
        alert(ui, &problem);
        return;
    }
    let mut on = app.web_search().enabled;
    let mut flipped = false;
    let label = lang.pick("Web search", "Recherche web", "Búsqueda web");
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(label);
    ui.bounded_scope(builder, |ui| {
        common::settings_list_card(ui, |ui| {
            common::settings_row(ui, |ui| {
                let width =
                    (ui.available_width() - common::SWITCH.x - crate::theme::SPACE_16).max(0.0);
                common::row_text(ui, width, |ui| {
                    ui.spacing_mut().item_spacing.y = SPACE_4;
                    field_label(ui, label);
                    if let Some(problem) = &view.problem {
                        alert(ui, problem);
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    flipped = switch(ui, &mut on, label, true).changed();
                });
            });
        });
    });
    if flipped {
        view.problem = app.set_web_search(on).err().map(|error| error.message);
    }
}

//! What the kernel draws for web search: the Web search switch in
//! Settings, on until you turn it off.

use app_core::App;
use egui::{Ui, UiBuilder, accesskit::Role};

use crate::{
    common::NodeBounds,
    kit::{ListCard, ListRow, alert, switch_row},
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
        ListCard::show(ui, |ui| {
            ListRow::show(ui, |ui| {
                flipped = switch_row(ui, label, None, &mut on, true, view.problem.as_deref());
            });
        });
    });
    if flipped {
        view.problem = app.set_web_search(on).err().map(|error| error.message);
    }
}

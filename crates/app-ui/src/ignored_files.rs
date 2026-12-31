//! The Ignored files page: the workspace's patterns, with a field to add
//! one and a button to remove each. Settings' Ignored files section
//! draws it.

use app_core::App;
use egui::{Key, RichText, Ui, UiBuilder, accesskit::Role};

use crate::{
    common::{self, NodeBounds},
    icons,
    kit::{self, Button, Input, ListRow, Size},
    theme::{BODY_SIZE, Palette, SPACE_4, SUPPORTING_SIZE},
};

/// What the page remembers between frames.
#[derive(Default)]
pub(crate) struct IgnoredFilesView {
    /// The pattern being typed.
    pattern: String,
    /// The pattern field took keyboard focus when the page opened.
    focused: bool,
}

/// Draw the page's contents for the open Ignored files list: each
/// pattern in a bordered row with its remove button, then the field that
/// adds one.
pub(crate) fn page(ui: &mut Ui, app: &mut App, view: &mut IgnoredFilesView) {
    let lang = app.lang();
    let Some(list) = app.ignored_files().cloned() else {
        return;
    };
    let palette = Palette::of(ui.ctx());
    let mut removed = None;
    for pattern in &list.patterns {
        ListRow::show(ui, |ui| {
            ui.label(RichText::new(pattern).monospace().size(BODY_SIZE));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = app_core::format_in!(
                    lang,
                    "Stop ignoring {pattern}",
                    "Ne plus ignorer {pattern}",
                    "Dejar de ignorar {pattern}"
                );
                let remove = Button::icon_only(icons::CLOSE, &label)
                    .size(Size::Sm)
                    .show(ui)
                    .on_hover_text(lang.pick(
                        "Stop ignoring",
                        "Ne plus ignorer",
                        "Dejar de ignorar",
                    ));
                if remove.clicked() {
                    removed = Some(pattern.clone());
                }
            });
        });
        kit::separator::hline(ui);
    }
    let mut add = false;
    ListRow::padded(ui, |ui| {
        // kit-ok: inline input and Add button bar
        ui.horizontal(|ui| {
            let button = Button::new(lang.pick("Add", "Ajouter", "Agregar"))
                .size(Size::Sm)
                .enabled(!view.pattern.trim().is_empty());
            let field = Input::new(&mut view.pattern)
                .hint("drafts/")
                .width(button.room_before(ui))
                .accessible_name(lang.pick(
                    "Pattern to ignore",
                    "Motif à ignorer",
                    "Patrón para ignorar",
                ))
                .show(ui);
            if !view.focused {
                view.focused = true;
                field.request_focus();
            }
            add |= field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            add |= button.show(ui).clicked();
        });
        ui.label(
            RichText::new(lang.pick(
                "Uses .gitignore patterns.",
                "Utilise les motifs .gitignore.",
                "Usa patrones .gitignore.",
            ))
            .size(SUPPORTING_SIZE)
            .color(palette.muted_foreground),
        );
        if let Some(problem) = &list.problem {
            let builder = UiBuilder::new().accessibility_role(Role::Alert);
            ui.bounded_scope(builder, |ui| {
                ui.add_space(SPACE_4);
                ui.label(
                    RichText::new(common::message(ui.ctx(), problem)).color(palette.destructive),
                );
            });
        }
    });
    if add {
        if app.add_ignored(&view.pattern) {
            view.pattern.clear();
        }
        // Keep typing patterns without reaching for the field.
        view.focused = false;
    }
    if let Some(pattern) = removed {
        app.remove_ignored(&pattern);
    }
}

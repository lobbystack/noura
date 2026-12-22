//! The Ignored files page: the workspace's patterns, with a field to add
//! one and a button to remove each. Settings' Ignored files section
//! draws it.

use app_core::App;
use egui::{Frame, Key, RichText, Stroke, TextEdit, Ui, UiBuilder, accesskit::Role};

use crate::theme::{HAIRLINE, SPACE_0, SPACE_4, SPACE_8, margin_xy};
use crate::{
    common::{Btn, NodeBounds, Size},
    icons,
    theme::{BODY_SIZE, Palette},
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
    if !list.patterns.is_empty() {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = SPACE_0;
            for (index, pattern) in list.patterns.iter().enumerate() {
                if index > 0 {
                    let y = ui.cursor().top();
                    ui.painter().hline(
                        ui.max_rect().x_range(),
                        y,
                        Stroke::new(HAIRLINE, palette.border),
                    );
                }
                Frame::new()
                    .inner_margin(margin_xy(SPACE_0, SPACE_4))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(pattern).monospace().size(BODY_SIZE));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let label = app_core::format_in!(
                                        lang,
                                        "Stop ignoring {pattern}",
                                        "Ne plus ignorer {pattern}",
                                        "Dejar de ignorar {pattern}"
                                    );
                                    let remove = Btn::icon_only(icons::CLOSE, &label)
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
                                },
                            );
                        });
                    });
            }
        });
        ui.add_space(SPACE_8);
    }
    let mut add = false;
    ui.horizontal(|ui| {
        let button = Btn::new(lang.pick("Add", "Ajouter", "Agregar"))
            .enabled(!view.pattern.trim().is_empty());
        let field = ui
            .add(
                TextEdit::singleline(&mut view.pattern)
                    .hint_text("drafts/")
                    .desired_width(button.room_before(ui)),
            )
            .accessible_name(lang.pick(
                "Pattern to ignore",
                "Motif à ignorer",
                "Patrón para ignorar",
            ));
        if !view.focused {
            view.focused = true;
            field.request_focus();
        }
        add |= field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        add |= button.show(ui).clicked();
    });
    if let Some(problem) = &list.problem {
        let builder = UiBuilder::new().accessibility_role(Role::Alert);
        ui.bounded_scope(builder, |ui| {
            ui.label(
                RichText::new(crate::common::message(ui.ctx(), problem)).color(palette.destructive),
            );
        });
    }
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

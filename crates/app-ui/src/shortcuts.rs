//! The Keyboard shortcuts page: every shortcut by area, from `app-core`'s
//! command registry and the keys each part of the window handles itself.
//! Each area lists its shortcuts as rows with dividers, the keys in caps
//! on the right.

use app_core::App;
use egui::{Align, Color32, Frame, Layout, RichText, Sense, Ui, UiBuilder, accesskit::Role, vec2};

use crate::theme::{SPACE_4, SPACE_8, SPACE_12, SPACE_16, SPACE_24, control_sm_radius, margin_xy};
use crate::{
    common::{self, NodeBounds},
    keys,
    theme::{BODY_SIZE, Palette, SUPPORTING_SIZE, Weight, font},
};

/// Draw the page's groups in `ui`.
pub(crate) fn page(ui: &mut Ui, app: &App) {
    let lang = app.lang();
    let platform = app.platform();
    let palette = Palette::of(ui.ctx());
    for group in app.shortcut_groups() {
        let title = match group.area {
            app_core::Area::Anywhere => lang.pick("Anywhere", "Partout", "En todas partes"),
            app_core::Area::FileTree => lang.pick("File tree", "Arborescence", "Árbol de archivos"),
            app_core::Area::Tabs => lang.pick("Tabs", "Onglets", "Pestañas"),
            app_core::Area::Pages => lang.pick("Pages", "Pages", "Páginas"),
            app_core::Area::Writing => lang.pick("Writing", "Rédaction", "Escritura"),
            app_core::Area::Note | app_core::Area::NoteSelection => {
                lang.pick("Notes", "Notes", "Notas")
            }
            app_core::Area::Pdf => "PDFs",
        };
        let group_builder = UiBuilder::new()
            .accessibility_role(Role::Group)
            .accessibility_label(title);
        ui.bounded_scope(group_builder, |ui| {
            ui.spacing_mut().item_spacing.y = SPACE_12;
            common::settings_heading(ui, title);
            common::settings_list_card(ui, |ui| {
                let builder = UiBuilder::new()
                    .accessibility_role(Role::List)
                    .accessibility_label(title);
                ui.bounded_scope(builder, |ui| {
                    for (row_index, entry) in group.entries.iter().enumerate() {
                        if row_index > 0 {
                            common::settings_divider(ui);
                        }
                        let keys = keys::shortcuts_text(&entry.shortcuts, platform, lang);
                        // Each row reads as its action, with its keys as the
                        // description.
                        let row = UiBuilder::new()
                            .accessibility_role(Role::ListItem)
                            .accessibility_label(&entry.label);
                        let response = ui
                            .bounded_scope(row, |ui| {
                                Frame::new()
                                    .inner_margin(margin_xy(SPACE_16, SPACE_8))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        common::centered_row(ui, 20.0, |ui| {
                                            ui.label(RichText::new(&entry.label).size(BODY_SIZE));
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    ui.spacing_mut().item_spacing.x = SPACE_4;
                                                    for (index, shortcut) in
                                                        entry.shortcuts.iter().enumerate().rev()
                                                    {
                                                        for key in
                                                            keys::shortcut_keys(shortcut, platform)
                                                                .iter()
                                                                .rev()
                                                        {
                                                            key_cap(ui, key, &palette);
                                                        }
                                                        if index > 0 {
                                                            ui.label(
                                                                RichText::new(
                                                                    lang.pick("or", "ou", "o"),
                                                                )
                                                                .size(SUPPORTING_SIZE)
                                                                .color(palette.muted_foreground),
                                                            );
                                                        }
                                                    }
                                                },
                                            );
                                        });
                                    });
                            })
                            .response;
                        ui.ctx().accesskit_node_builder(response.id, |node| {
                            node.set_description(keys.clone());
                            node.set_keyboard_shortcut(keys);
                        });
                    }
                });
            });
        });
        ui.add_space(SPACE_24);
    }
}

/// One key in the legacy key cap: 20 px high, rounded, on the muted fill.
fn key_cap(ui: &mut Ui, key: &str, palette: &Palette) {
    let font = font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium);
    let galley = ui
        .painter()
        .layout_no_wrap(key.to_owned(), font, Color32::PLACEHOLDER);
    let width = (galley.size().x + SPACE_8).max(20.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 20.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, control_sm_radius(), palette.muted);
    ui.painter().galley(
        rect.center() - galley.size() / 2.0,
        galley,
        palette.muted_foreground,
    );
}

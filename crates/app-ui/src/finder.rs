//! Search's contents part: the type, folder and tag filters it offers
//! filtered to contents, the rows of files found by their text, and why
//! the index couldn't answer. `palette.rs` draws the dialog, its field
//! and the list around them.

use app_core::{App, SearchHit, SearchState};
use egui::{
    Align2, Color32, Frame, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder,
    WidgetInfo, accesskit::Role, vec2,
};

use crate::theme::{
    HAIRLINE, SPACE_4, SPACE_6, SPACE_8, SPACE_12, Weight, control_sm_radius, font, margin_xy, pill,
};
use crate::{
    common::{self, NodeBounds, mix},
    palette::Row,
    theme::{Palette as Theme, SUPPORTING_SIZE},
};

/// A search row: the title and type, then the folder and matching text.
const HIT_ROW_HEIGHT: f32 = 48.0;

/// Search's filters: pill chips for each object type the index holds, and
/// fields for a folder and a tag.
pub(crate) fn filters(ui: &mut Ui, app: &mut App) {
    let lang = app.lang();
    let Some(search) = app.palette() else {
        return;
    };
    let types = search.types.clone();
    let mut chosen_type = search.query.object_type.clone();
    let mut folder = search.query.folder.clone();
    let mut tag = search.query.tag.clone();
    let before = chosen_type.clone();
    let palette = Theme::of(ui.ctx());
    ui.add_space(SPACE_6); // half-step: the search field to its filters
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_4;
        ui.label(
            RichText::new(lang.pick("Type", "Type", "Tipo"))
                .size(SUPPORTING_SIZE)
                .color(palette.muted_foreground),
        );
        ui.add_space(SPACE_4);
        if filter_chip(
            ui,
            lang.pick("All", "Toutes", "Todas"),
            chosen_type.is_none(),
            &palette,
        )
        .clicked()
        {
            chosen_type = None;
        }
        for object_type in &types {
            let selected = chosen_type.as_deref() == Some(object_type.as_str());
            if filter_chip(ui, &type_label(object_type), selected, &palette).clicked() {
                chosen_type = Some(object_type.clone());
            }
        }
    });
    let mut folder_changed = false;
    let mut tag_changed = false;
    ui.horizontal(|ui| {
        let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
        folder_changed = ui
            .add(
                TextEdit::singleline(&mut folder)
                    .hint_text(lang.pick("Any folder", "Tous les dossiers", "Cualquier carpeta"))
                    .desired_width(width),
            )
            .accessible_name(lang.pick("Folder", "Dossier", "Carpeta"))
            .changed();
        tag_changed = ui
            .add(
                TextEdit::singleline(&mut tag)
                    .hint_text(lang.pick("Any tag", "Toutes les étiquettes", "Cualquier etiqueta"))
                    .desired_width(width),
            )
            .accessible_name(lang.pick("Tag", "Étiquette", "Etiqueta"))
            .changed();
    });
    if chosen_type != before {
        app.set_search_type(chosen_type.as_deref());
    }
    if folder_changed {
        app.set_search_folder(&folder);
    }
    if tag_changed {
        app.set_search_tag(&tag);
    }
}

/// A Noura pill filter chip for Search's object-type filter.
fn filter_chip(ui: &mut Ui, label: &str, selected: bool, palette: &Theme) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium),
        Color32::PLACEHOLDER,
    );
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 2.0 * SPACE_8, 24.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let pressed = response.is_pointer_button_down_on();
        let hovered = response.hovered();
        let (fill, ink, stroke) = if selected {
            let fill = if pressed {
                palette.primary.gamma_multiply(0.74)
            } else if hovered {
                palette.primary.gamma_multiply(0.86)
            } else {
                palette.primary
            };
            (fill, palette.primary_foreground, Stroke::NONE)
        } else {
            let fill = if pressed {
                mix(palette.control_hover, palette.foreground, 0.04)
            } else if hovered {
                palette.control_hover
            } else {
                palette.control
            };
            let ink = if pressed || hovered {
                palette.foreground
            } else {
                palette.muted_foreground
            };
            (fill, ink, Stroke::new(HAIRLINE, palette.border))
        };
        let paint_rect = if pressed { rect.shrink(0.5) } else { rect };
        painter.rect(paint_rect, pill(), fill, stroke, StrokeKind::Inside);
        if response.has_focus() {
            common::focus_ring(painter, paint_rect, pill(), palette);
        }
        let at = Align2::CENTER_CENTER.anchor_size(paint_rect.center(), galley.size());
        painter.galley(at.min, galley, ink);
    }
    response
}

/// An object type as the palette shows it: `task` reads "Task".
fn type_label(object_type: &str) -> String {
    let mut letters = object_type.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// Why the index couldn't answer, as an alert under the rows.
pub(crate) fn failure(ui: &mut Ui, app: &App, theme: &Theme) {
    let Some(SearchState::Failed(error)) = app.palette().map(|palette| &palette.state) else {
        return;
    };
    let message = crate::common::message(ui.ctx(), &error.message);
    let builder = UiBuilder::new()
        .accessibility_role(Role::Alert)
        .accessibility_label(message.as_ref());
    ui.bounded_scope(builder, |ui| {
        Frame::new()
            .fill(theme.destructive.gamma_multiply(0.08))
            .stroke(Stroke::new(HAIRLINE, theme.destructive.gamma_multiply(0.3)))
            .corner_radius(control_sm_radius())
            .inner_margin(margin_xy(SPACE_12, SPACE_8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(message.as_ref())
                        .size(SUPPORTING_SIZE)
                        .color(theme.destructive),
                );
            });
    });
}

/// A file found by its text: the title and type, then the folder and
/// matching text.
pub(crate) fn hit_row(hit: &SearchHit) -> Row {
    let object_type = hit.object_type.as_deref().map(type_label);
    let second_line = [hit.folder.as_str(), hit.snippet.trim()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" \u{b7} ");
    let description = [
        object_type.as_deref().unwrap_or(""),
        hit.folder.as_str(),
        hit.snippet.trim(),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(". ");
    Row {
        label: hit.title.clone(),
        detail: object_type.unwrap_or_default(),
        second_line: Some(second_line),
        description,
        shortcut: None,
        height: HIT_ROW_HEIGHT,
    }
}

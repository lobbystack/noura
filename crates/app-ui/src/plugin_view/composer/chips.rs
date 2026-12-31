//! Files as chips: a small picture or an icon, and the name. The ones
//! attached to the message you write stand over its text with a button
//! that takes each off; the ones in a message you sent open.

use std::sync::Arc;

use app_core::{ChatAttachment, FileKind, i18n::Lang};
use egui::{
    Align2, Color32, CornerRadius, Galley, Id, Image, Rect, Response, ScrollArea, Sense, Stroke,
    StrokeKind, TextureHandle, Ui, UiBuilder, WidgetInfo, accesskit::Role, load::SizedTexture,
    pos2, vec2,
};

use super::{at_menu::of_kind, pictures::Picture, written::shortened};
use crate::{
    common::{NodeBounds, mix},
    icons,
    kit::{Button, Size},
    plugin_view::grouped_picker::line,
    theme::{
        BODY_SIZE, CONTROL_HEIGHT, HAIRLINE, ICON_SMALL, Palette, ROW_HEIGHT, SPACE_4, SPACE_8,
        SPACE_12, SUPPORTING_SIZE, Weight, control_radius, control_sm_radius, font,
    },
};

/// A chip's picture, and the room around it.
const TILE: f32 = 24.0;
const INSET: f32 = SPACE_4;

/// How many pixels a chip's picture is made at.
pub(super) const TILE_PIXELS: u32 = 96;

/// How tall the chips over the text run before they scroll: two rows and
/// half of a third, which says there's more.
const TALLEST: f32 = (CONTROL_HEIGHT + SPACE_8) * 2.5;

/// `name` in at most `width` points, cut in its middle when it needs more.
fn fitted(ui: &Ui, name: &str, width: f32) -> (Arc<Galley>, bool) {
    let font = font(ui.ctx(), BODY_SIZE, Weight::Regular);
    let whole = line(ui, name, font.clone(), f32::INFINITY);
    if whole.size().x <= width {
        return (whole, false);
    }
    let (mut fits, mut over) = (1, name.chars().count());
    while over - fits > 1 {
        let middle = usize::midpoint(fits, over);
        let cut = line(ui, &shortened(name, middle), font.clone(), f32::INFINITY);
        if cut.size().x <= width {
            fits = middle;
        } else {
            over = middle;
        }
    }
    (line(ui, &shortened(name, fits), font, width), true)
}

/// `texture` filling `rect`, with what's over cut from its middle.
pub(super) fn paint_picture(ui: &Ui, rect: Rect, texture: &TextureHandle, corner: CornerRadius) {
    let size = texture.size_vec2();
    let shown = rect.size() / (rect.width() / size.x).max(rect.height() / size.y) / size;
    Image::from_texture(SizedTexture::from_handle(texture))
        .uv(Rect::from_center_size(pos2(0.5, 0.5), shown))
        .corner_radius(corner)
        .paint_at(ui, rect);
}

/// The picture `picture` filling `rect`, or the icon of its `kind`.
fn paint_tile(ui: &Ui, rect: Rect, picture: Option<&Picture>, kind: FileKind) {
    let palette = Palette::of(ui.ctx());
    if let Some(Picture::Ready(texture)) = picture {
        paint_picture(ui, rect, texture, control_sm_radius());
        return;
    }
    let mark = Rect::from_center_size(rect.center(), vec2(ICON_SMALL, ICON_SMALL));
    icons::paint(
        ui.painter(),
        of_kind(kind),
        mark,
        palette.muted_foreground,
        false,
    );
}

/// The files `files`, wrapped and scrolling past [`TALLEST`]. Returns the
/// ID of the one whose remove button you pressed.
pub(super) fn attached(
    ui: &mut Ui,
    id: Id,
    files: &[&ChatAttachment],
    lang: Lang,
    picture: impl Fn(&ChatAttachment) -> Option<Picture>,
) -> Option<String> {
    let mut removed = None;
    let list = lang.pick("Attached files", "Fichiers joints", "Archivos adjuntos");
    let count_id = id.with("chips");
    let before = ui.data(|data| data.get_temp::<usize>(count_id));
    ui.data_mut(|data| data.insert_temp(count_id, files.len()));
    let added = before.is_some_and(|before| before < files.len());
    let builder = UiBuilder::new()
        .accessibility_role(Role::List)
        .accessibility_label(list);
    ui.bounded_scope(builder, |ui| {
        ScrollArea::vertical()
            .id_salt(id.with("files"))
            .max_height(TALLEST)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(SPACE_8, SPACE_8);
                    for file in files {
                        if chip(ui, file, lang, picture(file).as_ref()) {
                            removed = Some(file.id.clone());
                        }
                    }
                });
                if added {
                    // The one you just added is in view.
                    ui.scroll_to_cursor(Some(egui::Align::Max));
                }
            });
    });
    ui.add_space(SPACE_4);
    removed
}

/// One attached file. Returns whether you took it off.
fn chip(ui: &mut Ui, file: &ChatAttachment, lang: Lang, picture: Option<&Picture>) -> bool {
    let palette = Palette::of(ui.ctx());
    let button = ROW_HEIGHT;
    let around = INSET + TILE + SPACE_4 + button + SPACE_4;
    let (name, cut) = fitted(ui, &file.name, ui.max_rect().width() - around);
    let width = around + name.size().x;
    let (_, rect) = ui.allocate_space(vec2(width, CONTROL_HEIGHT));
    let response = ui.interact(rect, ui.scope_id().with(&file.id), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::ListItem, true, &file.name));
    frame(ui, rect, palette.control);
    let tile = tile_of(rect);
    paint_tile(ui, tile, picture, file.kind);
    let left = tile.right() + SPACE_4;
    let at = Align2::LEFT_CENTER.anchor_size(pos2(left, rect.center().y), name.size());
    ui.painter().galley(at.min, name, palette.foreground);
    if cut {
        response.on_hover_text(&file.name);
    }
    let end = Rect::from_center_size(
        pos2(rect.right() - SPACE_4 - button / 2.0, rect.center().y),
        vec2(button, button),
    );
    let label = match lang {
        Lang::En => format!("Remove {}", file.name),
        Lang::Fr => format!("Retirer {}", file.name),
        Lang::Es => format!("Quitar {}", file.name),
    };
    let mut slot = ui.new_child(UiBuilder::new().id_salt(&file.id).max_rect(end));
    Button::icon_only(icons::CLOSE, &label)
        .quiet()
        .size(Size::Sm)
        .show(&mut slot)
        .clicked()
}

fn tile_of(chip: Rect) -> Rect {
    Rect::from_center_size(
        pos2(chip.left() + INSET + TILE / 2.0, chip.center().y),
        vec2(TILE, TILE),
    )
}

fn frame(ui: &Ui, rect: Rect, fill: Color32) {
    let border = Stroke::new(HAIRLINE, Palette::of(ui.ctx()).border);
    ui.painter()
        .rect(rect, control_radius(), fill, border, StrokeKind::Inside);
}

/// What says a file a message names is gone.
pub(super) fn missing(lang: Lang) -> &'static str {
    lang.pick("Missing", "Introuvable", "No encontrado")
}

/// How wide [`sent`] draws in `room`.
pub(super) fn sent_width(ui: &Ui, name: &str, gone: bool, lang: Lang, room: f32) -> f32 {
    let around = around_sent(note(ui, gone, lang).as_deref());
    around + fitted(ui, name, room - around).0.size().x
}

/// What [`sent`] takes beside the name.
fn around_sent(note: Option<&Galley>) -> f32 {
    let note = note.map_or(0.0, |note| SPACE_8 + note.size().x);
    INSET + TILE + SPACE_4 + note + SPACE_12
}

/// What a chip says after its name when its file is `gone`.
fn note(ui: &Ui, gone: bool, lang: Lang) -> Option<Arc<Galley>> {
    let quiet = font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular);
    gone.then(|| line(ui, missing(lang), quiet, f32::INFINITY))
}

/// A file in a message you sent. It opens on a click, unless it's `gone`,
/// which it says.
pub(super) fn sent(ui: &mut Ui, name: &str, kind: FileKind, gone: bool, lang: Lang) -> Response {
    let palette = Palette::of(ui.ctx());
    let note = note(ui, gone, lang);
    let around = around_sent(note.as_deref());
    // A hair more, as the slot is exactly as wide as the name needs.
    let (text, cut) = fitted(ui, name, ui.available_width() - around + 0.5);
    let width = around + text.size().x;
    let sense = if gone { Sense::hover() } else { Sense::click() };
    let (rect, response) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT), sense);
    response.widget_info(|| {
        if gone {
            WidgetInfo::labeled(Role::Label, true, format!("{name}, {}", missing(lang)))
        } else {
            WidgetInfo::labeled(Role::Button, true, name)
        }
    });
    let lit = !gone && (response.hovered() || response.has_focus());
    let fill = if lit {
        mix(palette.muted, palette.foreground, 0.05)
    } else {
        palette.muted
    };
    frame(ui, rect, fill);
    let tile = tile_of(rect);
    paint_tile(ui, tile, None, kind);
    let left = tile.right() + SPACE_4;
    let ink = if gone {
        palette.muted_foreground
    } else {
        palette.foreground
    };
    let at = Align2::LEFT_CENTER.anchor_size(pos2(left, rect.center().y), text.size());
    let end = at.right();
    ui.painter().galley(at.min, text, ink);
    if let Some(note) = note {
        let at = pos2(end + SPACE_8, rect.center().y - note.size().y / 2.0);
        ui.painter().galley(at, note, palette.destructive);
    }
    if response.has_focus() {
        crate::common::focus_ring(ui.painter(), rect, control_radius(), &palette);
    }
    if cut {
        response.on_hover_text(name)
    } else {
        response
    }
}

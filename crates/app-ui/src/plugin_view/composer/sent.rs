//! The files of a message you sent: its pictures and its other files over
//! its bubble, and in the bubble the name of each file it mentions in
//! place of the link its text holds. Each opens in Noura on a click, and
//! one that's gone says so.

use std::{ops::Range, sync::Arc};

use app_core::{FileKind, MessageFile, OpenAs, i18n::Lang};
use egui::{
    CursorIcon, Galley, Id, Label, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2, WidgetInfo,
    accesskit::Role,
    text::{CCursor, LayoutJob},
    vec2,
};

use super::{
    chips, parts,
    pictures::{self, Picture},
};
use crate::{
    plugin_view::Kit,
    theme::{
        BODY_SIZE, CONTROL_HEIGHT, HAIRLINE, ICON_SMALL, Palette, SPACE_8, SUPPORTING_SIZE, Weight,
        anim_time, card_radius, font,
    },
};

/// How tall one picture alone draws, and the narrowest and widest.
const ALONE: f32 = 160.0;
const ALONE_WIDTHS: (f32, f32) = (80.0, 320.0);

/// The side of each picture among several.
const TILE: f32 = 96.0;

/// How many pixels a picture's longer side is made at.
const PIXELS: u32 = 640;

const GAP: f32 = SPACE_8;

/// A message as it draws, kept while its text and the workspace's files
/// stay the same.
struct Read {
    text: String,
    version: u64,
    pictures: Vec<MessageFile>,
    files: Vec<MessageFile>,
    /// The text without its attachments, and with names for links.
    body: String,
    /// The bytes of `body` that name a file.
    names: Vec<(Range<usize>, MessageFile)>,
}

fn read(ui: &Ui, id: Id, text: &str, kit: &Kit) -> Arc<Read> {
    let version = kit.app.chat_files_version();
    let held: Option<Arc<Read>> = ui.data(|data| data.get_temp(id));
    if let Some(held) = held
        && held.version == version
        && held.text == text
    {
        return held;
    }
    let mut read = Read {
        text: text.to_owned(),
        version,
        pictures: Vec::new(),
        files: Vec::new(),
        body: String::new(),
        names: Vec::new(),
    };
    let mut from = 0;
    for file in kit.app.message_files(text) {
        read.body.push_str(&text[from..file.range.start]);
        from = file.range.end;
        if !file.attached {
            let start = read.body.len();
            read.body.push_str(&file.name);
            read.names.push((start..read.body.len(), file));
        } else if file.kind == FileKind::Image && file.path.is_some() {
            read.pictures.push(file);
        } else {
            read.files.push(file);
        }
    }
    read.body.push_str(&text[from..]);
    read.body.truncate(read.body.trim_end().len());
    let read = Arc::new(read);
    ui.data_mut(|data| data.insert_temp(id, read.clone()));
    read
}

/// Whether the message `text` of the node `node` would draw the files it
/// drew last. One whose files changed can be taller or shorter now.
pub(in crate::plugin_view) fn settled(ui: &Ui, node: &str, text: &str, kit: &Kit) -> bool {
    if !text.contains("[[") {
        return true;
    }
    let held: Option<Arc<Read>> = ui.data(|data| data.get_temp(kit.id(node).with("files")));
    held.is_some_and(|held| held.version == kit.app.chat_files_version())
}

/// How much of its color a message keeps while it waits, and how long it
/// takes to light up once it's read, in seconds.
const WAITING: f32 = 0.6;
const LIGHT_UP: f32 = 0.2;

/// How tall a bubble of one line is.
const LAST_LINE: f32 = 38.0;

/// Your message `text`, from the node `node`. `bubble` draws the text and
/// returns where, laid out as it drew. While the model hasn't read it,
/// `waits` says so beside it, and it dims.
pub(in crate::plugin_view) fn message(
    ui: &mut Ui,
    node: &str,
    text: &str,
    waits: Option<&str>,
    kit: &mut Kit,
    bubble: impl FnOnce(&mut Ui, LayoutJob) -> (Pos2, Arc<Galley>),
) {
    let id = kit.id(node).with("waits");
    let dim = ui
        .ctx()
        .animate_bool_with_time(id, waits.is_some(), anim_time(ui.ctx(), LIGHT_UP));
    let drawn = ui.scope(|ui| {
        ui.multiply_opacity(egui::lerp(1.0..=WAITING, dim));
        sent(ui, node, text, kit, bubble);
    });
    if let Some(waits) = waits {
        beside(ui, waits, drawn.response.rect);
    }
}

/// `note` before the message drawn at `message`, on its last line. A column
/// too narrow for that has it under the message.
fn beside(ui: &mut Ui, note: &str, message: Rect) {
    let palette = Palette::of(ui.ctx());
    let small = font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular);
    let color = palette.muted_foreground;
    let size = ui
        .painter()
        .layout_no_wrap(note.to_owned(), small.clone(), color)
        .size();
    let label = Label::new(RichText::new(note).font(small).color(color)).extend();
    let end = message.left() - GAP;
    if end - size.x < ui.max_rect().left() {
        ui.add(label);
        return;
    }
    let middle = message.bottom() - message.height().min(LAST_LINE) / 2.0;
    let at = Rect::from_min_size(egui::pos2(end - size.x, middle - size.y / 2.0), size);
    let mut slot = ui.new_child(UiBuilder::new().id_salt("waits").max_rect(at));
    slot.add(label);
}

fn sent(
    ui: &mut Ui,
    node: &str,
    text: &str,
    kit: &mut Kit,
    bubble: impl FnOnce(&mut Ui, LayoutJob) -> (Pos2, Arc<Galley>),
) {
    let palette = Palette::of(ui.ctx());
    let body = font(ui.ctx(), BODY_SIZE, Weight::Regular);
    if !text.contains("[[") {
        bubble(
            ui,
            LayoutJob::simple(text.to_owned(), body, palette.foreground, f32::INFINITY),
        );
        return;
    }
    let id = kit.id(node).with("files");
    let read = read(ui, id, text, kit);
    let lang = kit.app.lang();
    let mut open = None;
    if !read.pictures.is_empty() {
        crate::image_decoders::install(ui.ctx());
        let shown: Vec<Picture> = read
            .pictures
            .iter()
            .map(|file| pictures::sent(ui.ctx(), kit.app, file, PIXELS))
            .collect();
        let sizes: Vec<Vec2> = match shown.as_slice() {
            [only] => vec![alone(only, ui.available_width())],
            all => vec![Vec2::splat(TILE); all.len()],
        };
        rows(ui, &sizes, |ui, index| {
            if picture(ui, &read.pictures[index], &shown[index]).clicked() {
                open.clone_from(&read.pictures[index].path);
            }
        });
    }
    if !read.files.is_empty() {
        let sizes: Vec<Vec2> = read
            .files
            .iter()
            .map(|file| {
                let gone = file.path.is_none();
                let width = chips::sent_width(ui, &file.name, gone, lang, ui.available_width());
                vec2(width, CONTROL_HEIGHT)
            })
            .collect();
        rows(ui, &sizes, |ui, index| {
            let file = &read.files[index];
            if chips::sent(ui, &file.name, file.kind, file.path.is_none(), lang).clicked() {
                open.clone_from(&file.path);
            }
        });
    }
    if !read.body.is_empty() {
        let mut job = LayoutJob::default();
        let ranges = read.names.iter().map(|(range, _)| range.clone());
        for (part, name) in parts(&read.body, ranges) {
            let color = match name.map(|index| &read.names[index].1.path) {
                Some(Some(_)) => palette.brand,
                Some(None) => palette.muted_foreground,
                None => palette.foreground,
            };
            let format = egui::TextFormat::simple(body.clone(), color);
            job.append(&read.body[part], 0.0, format);
        }
        let (at, galley) = bubble(ui, job);
        for (index, (range, file)) in read.names.iter().enumerate() {
            let rects = rects(&galley, &read.body, range, at);
            if name(ui, id.with(("name", index)), &rects, file, lang) {
                open.clone_from(&file.path);
            }
        }
    }
    if let Some(path) = open {
        kit.app.open_file(&path, OpenAs::Preview);
    }
}

/// Draw things of `sizes` in rows that end at the end of the line.
fn rows(ui: &mut Ui, sizes: &[Vec2], mut draw: impl FnMut(&mut Ui, usize)) {
    let room = ui.available_width();
    let mut from = 0;
    while from < sizes.len() {
        let mut to = from + 1;
        let mut width = sizes[from].x;
        while to < sizes.len() && width + GAP + sizes[to].x <= room {
            width += GAP + sizes[to].x;
            to += 1;
        }
        let height = sizes[from..to]
            .iter()
            .map(|size| size.y)
            .fold(0.0, f32::max);
        let (row, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let mut at = row.min;
        for (index, size) in sizes.iter().enumerate().take(to).skip(from) {
            let mut slot = ui.new_child(
                UiBuilder::new()
                    .id_salt(("file", index))
                    .max_rect(Rect::from_min_size(at, *size)),
            );
            draw(&mut slot, index);
            at.x += size.x + GAP;
        }
        from = to;
    }
}

/// The size of a picture alone: always as tall, so nothing moves up or
/// down once it loads.
fn alone(picture: &Picture, room: f32) -> Vec2 {
    let shape = match picture {
        Picture::Ready(texture) => texture.aspect_ratio(),
        _ => 4.0 / 3.0,
    };
    let (narrow, wide) = ALONE_WIDTHS;
    vec2((ALONE * shape).clamp(narrow, wide).min(room), ALONE)
}

fn picture(ui: &mut Ui, file: &MessageFile, picture: &Picture) -> Response {
    let palette = Palette::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &file.name));
    ui.painter().rect_filled(rect, card_radius(), palette.muted);
    match picture {
        Picture::Loading => {}
        Picture::Ready(texture) => chips::paint_picture(ui, rect, texture, card_radius()),
        Picture::Failed => {
            let mark = Rect::from_center_size(rect.center(), Vec2::splat(ICON_SMALL));
            let ink = palette.muted_foreground;
            crate::icons::paint(ui.painter(), crate::icons::IMAGE, mark, ink, false);
        }
    }
    ui.painter().rect_stroke(
        rect,
        card_radius(),
        Stroke::new(HAIRLINE, palette.border),
        StrokeKind::Inside,
    );
    if response.has_focus() {
        crate::common::focus_ring(ui.painter(), rect, card_radius(), &palette);
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(&file.name)
}

/// Where the bytes `range` of `text` drew, one rectangle a line, in
/// `galley` drawn at `at`.
fn rects(galley: &Galley, text: &str, range: &Range<usize>, at: Pos2) -> Vec<Rect> {
    let start = text[..range.start].chars().count();
    let end = start + text[range.clone()].chars().count();
    let mut rects: Vec<Rect> = Vec::new();
    for index in start..end {
        let from = galley.pos_from_cursor(CCursor::new(index));
        let to = galley.pos_from_cursor(CCursor::new(index + 1));
        // The last letter of a line ends where the next line starts.
        let right = if to.top() == from.top() {
            to.left()
        } else {
            from.left()
        };
        let letter =
            Rect::from_min_max(from.min, egui::pos2(right.max(from.left()), from.bottom()))
                .translate(at.to_vec2());
        match rects.last_mut() {
            Some(line) if line.top() == letter.top() => *line = line.union(letter),
            _ => rects.push(letter),
        }
    }
    rects
}

/// The name of a mentioned file, over the text that shows it. Returns
/// whether you clicked it.
fn name(ui: &Ui, id: Id, rects: &[Rect], file: &MessageFile, lang: Lang) -> bool {
    let gone = file.path.is_none();
    let palette = Palette::of(ui.ctx());
    let sense = if gone { Sense::hover() } else { Sense::click() };
    let responses: Vec<Response> = rects
        .iter()
        .enumerate()
        .map(|(line, rect)| ui.interact(*rect, id.with(line), sense))
        .collect();
    let Some(first) = responses.first() else {
        return false;
    };
    first.widget_info(|| {
        if gone {
            let missing = chips::missing(lang);
            WidgetInfo::labeled(Role::Label, true, format!("{}, {missing}", file.name))
        } else {
            WidgetInfo::labeled(Role::Link, true, &file.name)
        }
    });
    if gone {
        for response in responses {
            response.on_hover_text(chips::missing(lang));
        }
        return false;
    }
    let lit = responses
        .iter()
        .any(|response| response.hovered() || response.has_focus());
    if lit {
        ui.set_cursor_icon(CursorIcon::PointingHand);
        for rect in rects {
            let line = Stroke::new(HAIRLINE, palette.brand);
            ui.painter()
                .hline(rect.x_range(), rect.bottom() - 1.0, line);
        }
    }
    responses.iter().any(Response::clicked)
}

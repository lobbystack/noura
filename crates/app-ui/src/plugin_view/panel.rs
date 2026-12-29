//! A properties panel at the top of its object's note: the first button
//! stands out, each row of actions says how they went after them, and long
//! text scrolls in place, so the note keeps its room and the buttons stay.

use app_core::{EditableStyle, ViewKind, ViewNode};
use egui::{
    Align, EventFilter, Id, IdSalt, Key, Layout, Modifiers, RichText, ScrollArea, Sense, Ui,
    UiBuilder, WidgetInfo, accesskit::Role, containers::scroll_area,
};

use super::{Kit, Place};
use crate::{
    common::focus_ring,
    markdown,
    theme::{Palette, control_sm_radius},
};

/// The tallest long text grows before it scrolls, about ten lines.
const TEXT_MOST: f32 = 240.0;

/// The least of long text that shows, two lines, even when the panel then
/// scrolls.
const TEXT_LEAST: f32 = 48.0;

/// How far an arrow key scrolls.
const LINE: f32 = 40.0;

/// The least room a line you type in takes beside other fields.
const LINE_LEAST: f32 = 180.0;

/// Whether `node` is a line you type in, such as a Transcription's
/// attendees.
fn is_line(node: &ViewNode) -> bool {
    matches!(
        node.kind,
        ViewKind::Editable {
            style: EditableStyle::Line,
            ..
        }
    )
}

/// How many of `nodes` share the panel's next row: buttons with the short
/// texts after them, such as Stop with its timer, or fields with the
/// buttons after them, up to a line you type in, which takes what's left.
/// Fields start a row of their own.
pub(super) fn row(nodes: &[ViewNode]) -> usize {
    let button = |node: &ViewNode| matches!(node.kind, ViewKind::Button { .. });
    let acts = nodes.first().is_some_and(button);
    let count = nodes
        .iter()
        .take_while(|node| match node.kind {
            ViewKind::Text(_) => acts,
            _ => super::inline(node) && (!acts || button(node)),
        })
        .count();
    let ends_with_line = !acts && nodes.get(count).is_some_and(is_line);
    count + usize::from(ends_with_line)
}

/// Draw the row `nodes`. Fields start a chip's inset to the left, so what
/// they show lines up with the note's text.
pub(super) fn draw_row(ui: &mut Ui, nodes: &[ViewNode], kit: &mut Kit) {
    let room = ui.available_rect_before_wrap();
    let mut rect = room;
    if !matches!(
        nodes.first().map(|node| &node.kind),
        Some(ViewKind::Button { .. })
    ) {
        rect.min.x -= super::edit::CHIP_INSET;
    }
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
    child.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = crate::theme::spacing(ui.ctx()).gap_inline;
        kit.in_row = true;
        for node in nodes {
            let starts = ui.cursor().left() <= ui.max_rect().left() + 0.5;
            if let ViewKind::Text(text) = &node.kind {
                status(ui, text, starts);
            } else if is_line(node) {
                if !starts && ui.available_size_before_wrap().x < LINE_LEAST {
                    ui.end_row();
                }
                // It takes its place as a chip does, so their texts stand on
                // one line.
                let size = egui::vec2(ui.available_size_before_wrap().x, super::edit::CHIP_HEIGHT);
                let place = ui
                    .scope(|ui| ui.allocate_exact_size(size, Sense::hover()).0)
                    .inner;
                let builder = UiBuilder::new()
                    .max_rect(place)
                    .layout(Layout::top_down(Align::Min));
                super::node(&mut ui.new_child(builder), node, kit);
            } else {
                super::wrapped(ui, node, kit);
            }
        }
        kit.in_row = false;
    });
    // What follows starts at the text's edge again.
    ui.advance_cursor_after_rect(child.min_rect().intersect(room));
}

/// What an action says about itself, quietly after it, or on a line of its
/// own when it's too long for what's left of the row, unless the row
/// `starts` with it.
fn status(ui: &mut Ui, text: &str, starts: bool) {
    let palette = Palette::of(ui.ctx());
    let words = RichText::new(text).color(palette.muted_foreground);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, palette.muted_foreground)
        .size()
        .x;
    if !starts && width > ui.available_size_before_wrap().x {
        ui.end_row();
    }
    if width <= ui.available_size_before_wrap().x {
        ui.add(egui::Label::new(words).extend());
    } else {
        let room = egui::vec2(ui.available_size_before_wrap().x, 0.0);
        ui.allocate_ui_with_layout(room, Layout::top_down(Align::Min), |ui| {
            ui.add(egui::Label::new(words).wrap());
        });
    }
}

/// What long text remembers between frames.
#[derive(Clone, Copy)]
struct Reading {
    /// How long the text was when last drawn.
    length: usize,
    /// It grows live (such as a live Transcript), so its end shows unless you
    /// scroll away.
    live: bool,
    /// Whether the view was at the bottom on the last frame it drew.
    at_bottom: bool,
    /// How far it's scrolled, how much of it shows and how tall it is.
    offset: f32,
    shown: f32,
    height: f32,
}

/// The formatted `text` of `node`, which scrolls once it's taller than its
/// room. Text that grows while it shows keeps its end in view, unless you
/// scrolled away from it. Opening a note during a live recording preserves its
/// scroll position or follows the live end instead of jumping to the top.
/// The keyboard scrolls it as well.
pub(super) fn long_text(ui: &mut Ui, node: &ViewNode, text: &str, kit: &mut Kit) {
    let id = kit.id(&node.id).with("long-text");
    let object_id = Id::unique(("long-text-object", kit.window, &kit.object, &node.id));
    let is_live_transcript = node.id == "transcript";
    let room = (kit.bottom - ui.cursor().top()).clamp(TEXT_LEAST, TEXT_MOST);
    let known: Option<Reading> = ui.data(|data| data.get_temp(id));
    let remembered: Option<Reading> =
        known.or_else(|| is_live_transcript.then(|| ui.data(|data| data.get_temp(object_id)))?);
    let mut reading = remembered.unwrap_or(Reading {
        length: text.len(),
        live: is_live_transcript,
        at_bottom: is_live_transcript,
        offset: 0.0,
        shown: 0.0,
        height: 0.0,
    });
    let end = (reading.height - reading.shown).max(0.0);
    let mut target: Option<f32> = None;
    let mut to_end = false;
    if is_live_transcript {
        if known.is_none() {
            match remembered {
                // Reopening the same live transcript while a recording is active:
                // keep following the live end if the user was at the bottom (or
                // if a brand-new shorter recording started), otherwise restore
                // the user's scrolled position.
                Some(prev) if !prev.at_bottom && text.len() >= prev.length => {
                    target = Some(prev.offset);
                }
                _ => {
                    reading.live = true;
                    reading.at_bottom = true;
                    to_end = true;
                }
            }
        } else if text.len() < reading.length {
            // A new recording replaced the transcript.
            reading.live = true;
            reading.at_bottom = true;
            to_end = true;
        } else if text.len() > reading.length && reading.at_bottom {
            to_end = true;
        }
    } else {
        target = known.is_none().then_some(0.0);
        if !reading.live && text.len() > reading.length {
            reading.live = true;
            to_end = reading.offset <= 0.0;
        }
    }
    let focused = ui.memory(|memory| memory.has_focus(id));
    if focused {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                id,
                EventFilter {
                    vertical_arrows: true,
                    ..EventFilter::default()
                },
            );
        });
        let page = reading.shown - LINE;
        let moved = ui.input_mut(|input| {
            [
                (Key::ArrowDown, reading.offset + LINE),
                (Key::ArrowUp, reading.offset - LINE),
                (Key::PageDown, reading.offset + page),
                (Key::PageUp, reading.offset - page),
                (Key::Home, 0.0),
                (Key::End, end),
            ]
            .into_iter()
            .find(|(key, _)| input.consume_key(Modifiers::NONE, *key))
        });
        if let Some((key, to)) = moved {
            to_end = key == Key::End;
            target = (!to_end).then_some(to.clamp(0.0, end));
        }
    }
    let salt = ("long-text", &kit.object, &node.id);
    if to_end {
        // A new scroll state keeps to the end, wherever it is once the text
        // that arrived in this frame is laid out.
        let area = ui.make_persistent_id(IdSalt::new(salt));
        scroll_area::State::default().store(ui.ctx(), area);
        ui.ctx().request_repaint();
    }
    let mut area = ScrollArea::vertical()
        .id_salt(salt)
        .max_height(room)
        .auto_shrink([false, true])
        // Where a key or restored offset goes counts for more than the end.
        .stick_to_bottom(target.is_none());
    if let Some(target) = target {
        area = area.vertical_scroll_offset(target);
    }
    let output = area.show(ui, |ui| {
        ui.set_width(ui.available_width());
        markdown::show(ui, text)
    });
    reading.length = text.len();
    reading.offset = output.state.clamped_offset().y;
    reading.height = output.content_size.y;
    // The area's own rect has the height it may take, not what it took.
    let mut shown = output.inner_rect;
    shown.set_height(shown.height().min(reading.height));
    reading.shown = shown.height();
    let max_offset = (reading.height - reading.shown).max(0.0);
    reading.at_bottom = to_end || max_offset <= 0.5 || (max_offset - reading.offset) <= 2.0;
    if let Some(url) = output.inner {
        kit.follow_link(&node.id, &url);
    }
    // Text that fits needs no keyboard.
    let sense = if reading.height > reading.shown + 0.5 {
        Sense::focusable_noninteractive()
    } else {
        Sense::hover()
    };
    let response = ui.interact(shown, id, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Document, true, kit.panel_name.as_str()));
    if response.has_focus() {
        let palette = Palette::of(ui.ctx());
        focus_ring(ui.painter(), response.rect, control_sm_radius(), &palette);
    }
    ui.data_mut(|data| {
        data.insert_temp(id, reading);
        if is_live_transcript {
            data.insert_temp(object_id, reading);
        }
    });
}

/// Whether the button `node` is the panel's first node, its one action
/// that stands out.
pub(super) fn leads(node: &ViewNode, kit: &Kit) -> bool {
    matches!(kit.place, Place::Panel(_)) && kit.leading.as_deref() == Some(node.id.as_str())
}

/// The id of the panel's scroll area in its note.
pub(crate) fn area(tab: app_core::TabId) -> Id {
    Id::unique(("note-plugin-panel", tab))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(kind: ViewKind) -> ViewNode {
        ViewNode {
            id: "node".to_owned(),
            kind,
            icon: None,
            children: Vec::new(),
        }
    }

    #[test]
    fn a_row_holds_actions_with_their_status_or_fields() {
        let button = || {
            node(ViewKind::Button {
                label: "Stop".to_owned(),
            })
        };
        let text = || node(ViewKind::Text("00:12".to_owned()));
        let field = || {
            node(ViewKind::DatePicker {
                label: "Due".to_owned(),
                value: None,
            })
        };
        let line = || {
            node(ViewKind::Editable {
                label: "Attendees".to_owned(),
                value: String::new(),
                style: EditableStyle::Line,
                focus: false,
                icon: None,
            })
        };
        assert_eq!(row(&[button(), text(), field()]), 2);
        assert_eq!(row(&[field(), button(), line(), button()]), 3);
        assert_eq!(row(&[line(), line()]), 1);
        assert_eq!(row(&[button(), line()]), 1);
        assert_eq!(row(&[button(), field()]), 1);
        assert_eq!(row(&[button(), text(), button(), text()]), 4);
        assert_eq!(row(&[field(), field(), button(), text()]), 3);
        assert_eq!(row(&[text(), button()]), 0);
    }
}

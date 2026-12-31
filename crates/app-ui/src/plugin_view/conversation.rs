//! Conversations: a column of messages in the middle of the page that
//! scrolls on its own and keeps to its end, your messages in a bubble at
//! the end of the line and the others as Markdown at the start, quiet
//! rows for the steps taken along the way that open to show what they
//! did, and a box to write the next message in, pinned under the column.
//!
//! The composer's text stays until the plugin draws the box with another
//! value or you send it, as a form's input does. Enter sends and
//! Shift-Enter starts a new line.

use app_core::{Field, InputValue, MessageAuthor, PluginEvent, Submission, ViewKind, ViewNode};
use std::{borrow::Cow, sync::Arc};

use egui::{
    Align, Align2, Color32, Frame, Galley, Id, Key, KeyboardShortcut, Label, Layout, Modifiers,
    Pos2, Rect, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, UiBuilder, WidgetInfo,
    accesskit::Role, pos2, scroll_area, text::LayoutJob, vec2,
};

mod footer;
mod motion;
mod steps;
mod stream;
mod words;

pub(super) use motion::Motion;
pub(super) use steps::activity;

use motion::{Rows, now};
use steps::{Leaving, under_way};
use stream::Stream;

use super::{
    Kit,
    composer::{self, Draft},
    form,
};
use crate::theme::{
    HAIRLINE, SPACE_4, SPACE_8, SPACE_12, SPACE_16, SPACE_24, SPACE_32, TITLE_SIZE, card_radius,
    margin, margin_xy, modal_radius, popover_frame, surface_shadow,
};
use crate::{
    common::{Btn, NodeBounds, Size, Variant, mix},
    icons, markdown, selection,
    theme::{BODY_SIZE, ICON_SMALL, Palette, SUPPORTING_SIZE, Weight, font, pill},
};

/// The widest a conversation's column runs, so its lines stay short enough
/// to read.
const COLUMN_WIDTH: f32 = 720.0;

/// The room on each side of the column on a narrow page, and under the
/// composer.
const GUTTER: f32 = 16.0;

/// The widest your bubble runs, as a share of the column.
const BUBBLE_SHARE: f32 = 0.8;

/// The tallest the composer's text grows before it scrolls.
const COMPOSER_TEXT_HEIGHT: f32 = 200.0;

/// The room the column has below its top, more than anything in it asks
/// for. egui lays out in steps of 1/32 of a point, which an `f32` keeps
/// only up to 524,288: with a taller column, lists and tables snap to
/// whole points, and a chat whose end falls between two moves on every
/// frame.
const COLUMN_ROOM: f32 = 100_000.0;

/// What a conversation remembers between frames.
#[derive(Clone, Default)]
struct Held {
    /// The first message it showed, which changes when another
    /// conversation takes its place, such as another chat.
    first: Option<String>,
    /// The step under way, and the row before it.
    under_way: Option<(String, Option<String>)>,
    /// The last step under way, as it leaves.
    leaving: Option<Leaving>,
    /// Scroll to the end next frame, as after a press of the button that
    /// goes back down.
    to_end: bool,
    /// How tall its composer drew last frame.
    composer: f32,
    /// The scroll offset of its end last frame.
    end: f32,
    /// Whether it kept to its end last frame.
    kept: bool,
    /// The waiting item IDs shown inline last frame.
    waiting_ids: Vec<String>,
}

/// The part of `page`, the room inside the page's 24-point margins, that a
/// conversation's column takes.
pub(super) fn column(page: Rect) -> Rect {
    let width = (page.width() + 48.0 - 2.0 * GUTTER).clamp(0.0, COLUMN_WIDTH);
    let left = page.center().x - width / 2.0;
    Rect::from_min_max(pos2(left, page.top()), pos2(left + width, page.bottom()))
}

/// A conversation: it takes the rest of the page, as a split does, with
/// its column in the middle and its composer at the bottom.
pub(super) fn conversation(ui: &mut Ui, node: &ViewNode, label: &str, kit: &mut Kit) {
    let mut available = ui.available_rect_before_wrap();
    available.min.y -= ui.spacing().item_spacing.y;
    let height = ui
        .clip_rect()
        .bottom()
        .min(available.bottom() + 24.0)
        .max(available.top() + 240.0)
        - available.top();
    // It runs past the page's 24-point margins to its edges, so the
    // scroll bar sits at the page's edge; only the page's own room counts
    // toward its size, so the page around it never scrolls.
    let rect = Rect::from_min_size(
        available.min - vec2(24.0, 0.0),
        vec2(available.width() + 48.0, height),
    );
    ui.allocate_rect(
        Rect::from_min_size(
            available.min,
            vec2(available.width(), (height - 24.0).max(0.0)),
        ),
        Sense::hover(),
    );
    let (body, composer) = match node.children.split_last() {
        Some((last, rest)) if matches!(last.kind, ViewKind::Composer { .. }) => (rest, Some(last)),
        _ => (node.children.as_slice(), None),
    };
    let in_column = column(available);
    let (left, column) = (in_column.left(), in_column.width());
    let held_id = kit.id(&node.id).with("conversation");
    let mut held: Held = ui.data(|data| data.get_temp(held_id)).unwrap_or_default();
    let quiet = std::mem::replace(&mut kit.quiet, true);
    let builder = UiBuilder::new()
        .max_rect(rect)
        .layout(Layout::top_down(Align::Min))
        .accessibility_role(Role::Log)
        .accessibility_label(label);
    let mut log = ui.new_child(builder);
    log.set_node_bounds(rect);
    let (waiting_scope, inline_waiting, answered, unread_divider) = match kit.place {
        super::Place::Page(page @ (app_core::CHAT_PAGE | app_core::ORBS_PAGE))
            if node.id == "conversation" =>
        {
            let scope = kit.app.waiting_scope(page);
            let (items, answered, unread_divider) = match &scope {
                app_core::WaitingScope::In(to) => (
                    crate::waiting::inline_items(kit.app, &scope),
                    kit.app.answered_choices(to),
                    kit.app.unread_divider(to),
                ),
                app_core::WaitingScope::All => (Vec::new(), Vec::new(), None),
            };
            (Some(scope), items, answered, unread_divider)
        }
        _ => (None, Vec::new(), Vec::new(), None),
    };
    if let Some(scope) = &waiting_scope {
        crate::waiting::note_drawn(ui, scope);
    }
    let waiting_ids: Vec<String> = inline_waiting.iter().map(|item| item.id.clone()).collect();
    let new_waiting = waiting_ids.iter().any(|id| !held.waiting_ids.contains(id));
    if new_waiting && held.kept {
        held.to_end = true;
    }
    let empty = body
        .iter()
        .all(|child| matches!(child.kind, ViewKind::Empty { .. }))
        && inline_waiting.is_empty();
    if empty && composer.is_none() {
        let area = Rect::from_min_max(pos2(left, rect.top()), pos2(left + column, rect.bottom()));
        let mut column_ui = log.new_child(
            UiBuilder::new()
                .max_rect(area)
                .layout(Layout::top_down(Align::Min)),
        );
        column_ui.spacing_mut().item_spacing.y = SPACE_16;
        for child in body {
            super::node(&mut column_ui, child, kit);
        }
    } else {
        let composer_top = match composer {
            Some(composer) => {
                let top = rect.bottom() - GUTTER - held.composer;
                // Room for the box at its tallest, so its text grows to its
                // whole height at once.
                let area =
                    Rect::from_min_size(pos2(left, top), vec2(column, 2.0 * COMPOSER_TEXT_HEIGHT));
                let mut composer_ui = log.new_child(
                    UiBuilder::new()
                        .max_rect(area)
                        .layout(Layout::top_down(Align::Min)),
                );
                super::node(&mut composer_ui, composer, kit);
                let drawn = composer_ui.min_rect().height();
                if (drawn - held.composer).abs() > 0.5 {
                    // Draw the frame again with the box in its new place.
                    // The repaint is for a frame that already started over.
                    held.composer = drawn;
                    ui.ctx().request_discard("the message box changed height");
                    ui.ctx().request_repaint();
                }
                top - SPACE_8
            }
            None => rect.bottom(),
        };
        if empty {
            let area = Rect::from_min_max(
                pos2(left, rect.top() + SPACE_32),
                pos2(left + column, composer_top),
            );
            let mut empty_ui = log.new_child(
                UiBuilder::new()
                    .max_rect(area)
                    .layout(Layout::top_down(Align::Min)),
            );
            empty_ui.spacing_mut().item_spacing.y = SPACE_16;
            for child in body {
                if let ViewKind::Empty { title, detail, .. } = &child.kind {
                    let builder = UiBuilder::new().accessibility_role(Role::Group);
                    empty_ui.bounded_scope(builder, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.spacing_mut().item_spacing.y = SPACE_8;
                            ui.label(RichText::new(title).font(font(
                                ui.ctx(),
                                TITLE_SIZE,
                                Weight::Semibold,
                            )));
                            if let Some(detail) = detail {
                                ui.label(
                                    RichText::new(detail)
                                        .size(BODY_SIZE)
                                        .color(Palette::of(ui.ctx()).muted_foreground),
                                );
                            }
                        });
                    });
                } else {
                    super::node(&mut empty_ui, child, kit);
                }
            }
        } else {
            let messages = Rect::from_min_max(rect.min, pos2(rect.right(), composer_top));
            messages_area(
                &mut log,
                node,
                body,
                (&inline_waiting, &answered, unread_divider.as_deref()),
                (messages, left, column),
                &mut held,
                kit,
            );
        }
    }
    kit.quiet = quiet;
    held.first = first(body);
    held.waiting_ids = waiting_ids;
    ui.data_mut(|data| data.insert_temp(held_id, held));
}

/// The node that tells a conversation from another: its first message. A
/// line above it can read the same in every chat.
fn first(body: &[ViewNode]) -> Option<String> {
    body.iter()
        .find(|child| matches!(child.kind, ViewKind::Message { .. }))
        .or(body.first())
        .map(|child| child.id.clone())
}

/// The conversation's messages in `area`, in the column at `left`
/// `column` points wide, scrolling on their own and keeping to the end,
/// with a button back to the end while you're scrolled up.
fn messages_area(
    ui: &mut Ui,
    node: &ViewNode,
    body: &[ViewNode],
    (inline_waiting, answered, unread_divider): (
        &[app_core::WaitingItem],
        &[app_core::AnsweredChoice],
        Option<&str>,
    ),
    (area, left, column): (Rect, f32, f32),
    held: &mut Held,
    kit: &mut Kit,
) {
    let lang = crate::common::lang(ui.ctx());
    let mut area_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(area)
            .layout(Layout::top_down(Align::Min)),
    );
    let salt = (&node.id, "messages");
    let id = area_ui.make_persistent_id(egui::IdSalt::new(salt));
    let mut scroll = ScrollArea::vertical()
        .id_salt(salt)
        .auto_shrink(false)
        .stick_to_bottom(true);
    let mut drawn = scroll_area::State::load(ui.ctx(), id)
        .unwrap_or_default()
        .unclamped_offset()
        .y;
    // Another conversation, such as another chat, opens at its end.
    let another = held.first != first(body);
    if held.to_end || another {
        // A new scroll state keeps to the end and has no speed left from
        // the old one. An offset past the end would spring back instead.
        scroll_area::State::default().store(ui.ctx(), id);
        drawn = held.end.max(0.0);
        scroll = scroll.vertical_scroll_offset(drawn);
        held.to_end = false;
    }
    // What grows on its own moves the messages up in the frame that draws
    // it, so the end stays where it is on screen.
    let (mut rows, taller) = begin(ui, body, (id, another), held, kit);
    let kept = held.kept && !another && drawn == held.end.max(0.0);
    let shift = if kept {
        (held.end + taller).max(0.0) - held.end.max(0.0)
    } else {
        0.0
    };
    // The room above and below the column takes up the shift, so it can't be
    // more. A row that came or left at once takes the slower way below.
    let shift = if shift.abs() > SPACE_24 { 0.0 } else { shift };
    drawn += shift;
    let output = scroll.show(&mut area_ui, |ui| {
        ui.set_width(ui.available_width());
        // Text you select can go on past what shows. The first line at
        // either end is far enough in that selecting it moves nothing.
        if let Some(pointer) = selection::dragging_from(ui, area) {
            let edges = area.expand2(vec2(0.0, SPACE_12));
            selection::scroll_near_edges(ui, edges, pointer);
        }
        ui.add_space(SPACE_24);
        let top = ui.cursor().top() - shift;
        // The column has no end of its own: it grows with what it holds.
        let rect = Rect::from_min_size(pos2(left, top), vec2(column, COLUMN_ROOM));
        ui.bounded_scope(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.set_width(column);
                ui.spacing_mut().item_spacing.y = ROWS;
                draw_rows(
                    ui,
                    body,
                    answered,
                    unread_divider,
                    &mut rows,
                    &mut held.leaving,
                    kit,
                );
                if !inline_waiting.is_empty() {
                    crate::waiting::inline_list(ui, kit.app, inline_waiting);
                }
            },
        );
        ui.add_space(SPACE_24 + shift);
    });
    debug_assert_eq!(output.id, id, "the scroll state is the messages' own");
    // Messages scrolled up past the top fade out under the page's title,
    // so none looks cut.
    let scrolled = output.state.clamped_offset().y.min(FADE);
    if scrolled > 0.5 {
        let palette = Palette::of(ui.ctx());
        fade(
            ui,
            Rect::from_min_size(area.min, vec2(area.width(), scrolled)),
            palette.background,
        );
    }
    ui.data_mut(|data| data.insert_temp(id.with("rows"), rows));
    let end = output.content_size.y - output.inner_rect.height();
    // egui draws the messages at the offset the last frame left, then moves
    // a column kept to its end to the new end for the next frame and asks
    // for none. When the end moved, this frame drew the messages at the old
    // one, and they would jump to the new one only when something next
    // asked for a frame, such as the caret blinking. The frame starts over
    // instead, at the new end.
    let kept_to_end = output.state.unclamped_offset().y == end.max(0.0);
    if kept_to_end && (drawn - end.max(0.0)).abs() > 0.1 {
        ui.ctx()
            .request_discard("the end of the conversation moved");
    }
    held.kept = kept_to_end;
    held.end = end;
    if output.state.clamped_offset().y < end - 4.0 {
        let button_rect = Rect::from_center_size(
            pos2(area.center().x, area.bottom() - 24.0),
            vec2(32.0, 32.0),
        );
        let mut button_ui = ui.new_child(UiBuilder::new().max_rect(button_rect));
        let palette = Palette::of(ui.ctx());
        let dark = ui.visuals().dark_mode;
        let (rect, response) = button_ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                lang.pick("Scroll to end", "Aller à la fin", "Ir al final"),
            )
        });
        if button_ui.is_rect_visible(rect) {
            let painter = button_ui.painter();
            let pressed = response.is_pointer_button_down_on();
            let hovered = response.hovered();
            let fill = if pressed {
                mix(palette.control_hover, palette.foreground, 0.04)
            } else if hovered {
                palette.control_hover
            } else {
                palette.surface
            };
            let paint_rect = if pressed { rect.shrink(0.5) } else { rect };
            painter.add(surface_shadow(dark).as_shape(paint_rect, pill()));
            painter.rect(
                paint_rect,
                pill(),
                fill,
                Stroke::new(HAIRLINE, palette.border),
                egui::StrokeKind::Inside,
            );
            if response.has_focus() {
                crate::common::focus_ring(painter, paint_rect, pill(), &palette);
            }
            let icon_rect =
                Rect::from_center_size(paint_rect.center(), vec2(ICON_SMALL, ICON_SMALL));
            icons::paint(
                painter,
                icons::CARET_DOWN,
                icon_rect,
                palette.foreground,
                false,
            );
        }
        if response.clicked() {
            held.to_end = true;
            ui.ctx().request_repaint();
        }
    }
}

/// The space between two rows of a conversation.
const ROWS: f32 = SPACE_16;

/// How long the room for what joins a message may take to open, in
/// seconds. It covers the whole of a row's move, whose last part is too
/// small to see.
const JOINS: f64 = 0.5;

/// How tall the fade at the top of scrolled messages runs.
const FADE: f32 = 24.0;

/// `color` over the top of `rect`, fading to nothing at its bottom.
fn fade(ui: &Ui, rect: Rect, color: Color32) {
    let mut mesh = egui::Mesh::default();
    let clear = Color32::TRANSPARENT;
    mesh.colored_vertex(rect.left_top(), color);
    mesh.colored_vertex(rect.right_top(), color);
    mesh.colored_vertex(rect.left_bottom(), clear);
    mesh.colored_vertex(rect.right_bottom(), clear);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// Get a conversation's rows ready to draw its nodes. The step under way
/// is one line that goes on from each step to the next, and closes once
/// the run ends. Returns the rows and how much taller they are than they
/// drew last.
fn begin(
    ui: &Ui,
    nodes: &[ViewNode],
    (id, another): (Id, bool),
    held: &mut Held,
    kit: &mut Kit,
) -> (Rows, f32) {
    let mut rows: Rows = ui
        .data_mut(|data| data.remove_temp(id.with("rows")))
        .filter(|_| !another)
        .unwrap_or_default();
    if another {
        held.under_way = None;
        held.leaving = None;
    }
    let live = nodes.iter().rposition(under_way);
    kit.motion = Motion {
        live: live.is_some(),
        ..Motion::default()
    };
    if let Some((was, after)) = held.under_way.take()
        && !nodes.iter().any(|node| node.id == was)
    {
        match live.map(|live| &nodes[live].id) {
            Some(now) => {
                steps::hand_over(ui, kit.id(&was), kit.id(now));
                rows.hand_over(&was, now);
            }
            None if !crate::theme::prefers_reduced_motion(ui.ctx()) => {
                held.leaving = Some(Leaving {
                    id: was,
                    after,
                    since: now(ui),
                    took: 0.0,
                    handed: 0.0,
                });
            }
            None => {}
        }
    }
    if let Some(live) = live {
        let before = live.checked_sub(1).map(|before| nodes[before].id.clone());
        held.under_way = Some((nodes[live].id.clone(), before));
    }
    let mut taller = rows.begin(ui, ROWS, groups(nodes).map(|group| group[0].id.as_str()));
    if let Some(leaving) = &held.leaving {
        taller -= leaving.took;
        if live.is_some() || crate::theme::prefers_reduced_motion(ui.ctx()) {
            held.leaving = None;
        } else {
            taller += leaving.takes(ui, ROWS);
        }
    }
    (rows, taller)
}

/// The rows of a conversation: each node, and each run of buttons as one.
fn groups(nodes: &[ViewNode]) -> impl Iterator<Item = &[ViewNode]> + Clone {
    let is_button = |node: &ViewNode| matches!(node.kind, ViewKind::Button { .. });
    nodes.chunk_by(move |one, next| is_button(one) && is_button(next))
}

/// The nodes of an open step.
fn blocks(ui: &mut Ui, nodes: &[ViewNode], id: Id, kit: &mut Kit) {
    let mut rows: Rows = ui.data_mut(|data| data.remove_temp(id)).unwrap_or_default();
    let motion = kit.motion;
    let space = ui.spacing().item_spacing.y;
    rows.begin(ui, space, groups(nodes).map(|group| group[0].id.as_str()));
    draw_rows(ui, nodes, &[], None, &mut rows, &mut None, kit);
    kit.motion = Motion {
        moves: kit.motion.moves,
        ..motion
    };
    ui.data_mut(|data| data.insert_temp(id, rows));
}

/// The messages out of view take their room without being drawn, so a long
/// chat costs little more than what shows of it.
struct Skips {
    /// Where the widget with the keyboard is. egui takes the keyboard from
    /// one that doesn't draw.
    focused: Option<Rect>,
}

/// Whether a frame can skip messages. It can't while something reads the
/// accessibility tree, which holds only what draws, while text is selected,
/// which can run through any message, or as a key moves the keyboard from
/// one widget to the next.
fn skips(ui: &Ui) -> Option<Skips> {
    let ctx = ui.ctx();
    let read = ctx.accesskit_node_builder(ui.unique_id(), |_| ()).is_some();
    let moves = ui.input(|input| {
        [
            Key::Tab,
            Key::ArrowUp,
            Key::ArrowDown,
            Key::ArrowLeft,
            Key::ArrowRight,
        ]
        .iter()
        .any(|key| input.key_pressed(*key))
    });
    if read || moves || ui.is_sizing_pass() || selection::has_selection(ui) {
        return None;
    }
    let focused = ctx.memory(|memory| memory.focused());
    Some(Skips {
        focused: focused
            .and_then(|id| ctx.read_response(id))
            .map(|response| response.rect),
    })
}

impl Skips {
    /// Whether a message at `place` is out of view and has no keyboard.
    fn out_of_view(&self, ui: &Ui, place: Rect) -> bool {
        let near = place.y_range().expand(SPACE_24);
        !near.intersects(ui.clip_rect().y_range())
            && !self
                .focused
                .is_some_and(|focused| near.intersects(focused.y_range()))
    }
}

/// Subtle `——— Unread ———` divider rendered before the first message that
/// arrived while this conversation was not open.
fn unread_divider_row(ui: &mut Ui) {
    let lang = crate::common::lang(ui.ctx());
    let palette = Palette::of(ui.ctx());
    let label = lang.pick("Unread", "Non lus", "No leídos");
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, label));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(
        label.to_owned(),
        font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium),
        palette.muted_foreground,
    );
    let text_rect = Align2::CENTER_CENTER.anchor_size(rect.center(), galley.size());
    let y = rect.center().y;
    let stroke = Stroke::new(HAIRLINE, palette.border);
    let left_end = (text_rect.left() - SPACE_12).max(rect.left());
    let right_start = (text_rect.right() + SPACE_12).min(rect.right());
    if left_end > rect.left() {
        painter.hline(rect.left()..=left_end, y, stroke);
    }
    if right_start < rect.right() {
        painter.hline(right_start..=rect.right(), y, stroke);
    }
    painter.galley(text_rect.min, galley, palette.muted_foreground);
}

/// `nodes` top to bottom, with more room around your messages and each run
/// of buttons on one row.
fn draw_rows(
    ui: &mut Ui,
    nodes: &[ViewNode],
    answered: &[app_core::AnsweredChoice],
    unread_divider: Option<&str>,
    rows: &mut Rows,
    leaving: &mut Option<Leaving>,
    kit: &mut Kit,
) {
    let yours = |node: &ViewNode| {
        matches!(
            node.kind,
            ViewKind::Message {
                author: MessageAuthor::You,
                ..
            }
        )
    };
    let time = now(ui);
    // Copy always shows on the newest answer that ended its turn.
    let newest = nodes
        .iter()
        .rev()
        .find(|node| footer::details(node).is_some())
        .map(|node| node.id.as_str());
    let skips = skips(ui);
    let mut last: Option<&ViewNode> = None;
    let mut drew_unread = false;
    for group in groups(nodes) {
        let node = &group[0];
        if !drew_unread && unread_divider.is_some_and(|id| group.iter().any(|item| item.id == id)) {
            unread_divider_row(ui);
            drew_unread = true;
        }
        if group.len() == 1
            && matches!(
                node.kind,
                ViewKind::Message {
                    author: MessageAuthor::You,
                    ..
                }
            )
            && answered.iter().any(|item| item.user_message_id == node.id)
        {
            continue;
        }
        let settled_choice = if group.len() == 1 && matches!(node.kind, ViewKind::Markdown(_)) {
            node.id
                .strip_suffix("-question")
                .and_then(|ask_id| answered.iter().find(|item| item.ask_message_id == ask_id))
        } else {
            None
        };
        let is_message = matches!(node.kind, ViewKind::Message { .. });
        let gone = leaving.as_mut().is_some_and(|leaving| {
            leaving.after.as_deref() == last.map(|last| last.id.as_str())
                && leaving.show(ui, kit.id(&leaving.id))
        });
        if gone {
            *leaving = None;
        }
        let apart = yours(node) && !last.is_some_and(yours);
        let more = last.map(|_| if apart { SPACE_8 } else { 0.0 });
        kit.motion.age = rows.age(&node.id, time);
        let details = footer::details(node);
        let room = details.map_or(0.0, |_| footer::ROOM);
        // The footer of a run that just ended takes over the room of the
        // line that said what it did, so nothing around it moves.
        let hands_over = leaving.as_mut().filter(|leaving| {
            details.is_some()
                && leaving.took == 0.0
                && leaving.after.as_deref() == Some(node.id.as_str())
        });
        let at_once = hands_over.is_some();
        if let Some(leaving) = hands_over {
            leaving.handed = room;
        }
        let above = ui.spacing().item_spacing.y + more.unwrap_or(0.0);
        let settled = match &node.kind {
            ViewKind::Message {
                author: MessageAuthor::You,
                text,
                ..
            } => composer::sent::settled(ui, &node.id, text, kit),
            _ => is_message,
        };
        let skipped = skips.as_ref().filter(|_| settled).and_then(|skips| {
            let size = rows.at_rest(node, ui.available_width())?;
            let place = Rect::from_min_size(ui.cursor().min, size + vec2(0.0, above));
            skips.out_of_view(ui, place).then_some(size)
        });
        let (moves, footing) = rows.show(ui, &node.id, more, (room, at_once), |ui| {
            kit.motion.grows = false;
            if let Some(size) = skipped {
                ui.allocate_space(size);
            } else if let Some(choice) = settled_choice {
                crate::waiting::answered_choice_card(ui, choice, ui.available_width());
            } else if let [node] = group {
                super::node(ui, node, kit);
                if yours(node) {
                    // The room below is part of the row, so it stays when
                    // what follows changes.
                    ui.add_space(SPACE_8 - ui.spacing().item_spacing.y);
                }
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = crate::theme::spacing(ui.ctx()).gap_inline;
                    for button in group {
                        super::node(ui, button, kit);
                    }
                });
            }
            kit.motion.grows
        });
        kit.motion.moves |= moves;
        if is_message && skipped.is_none() {
            rows.keep(node);
        }
        if let Some(details) = details {
            let newest = newest == Some(node.id.as_str());
            footer::show(ui, node, details, &footing, newest, kit);
        }
        last = group.last();
    }
    if let Some(gone) = leaving
        && gone.after.as_deref() == last.map(|last| last.id.as_str())
        && gone.show(ui, kit.id(&gone.id))
    {
        *leaving = None;
    }
    kit.motion.moves |= leaving.is_some();
}

/// A quiet line of text, as a conversation shows its text.
pub(super) fn quiet_line(ui: &mut Ui, text: &str) {
    let palette = Palette::of(ui.ctx());
    let text = RichText::new(text)
        .size(SUPPORTING_SIZE)
        .color(palette.muted_foreground);
    selection::label(ui, Label::new(text).wrap());
}

/// A message: yours in a bubble at the end of the line, as you wrote it;
/// another's as Markdown at the start, with no bubble, and what it drew on
/// under it. A quiet line and a warning go under it, then its footer, which
/// [`draw_rows`] draws.
pub(super) fn message(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    let ViewKind::Message {
        author,
        label,
        text,
        detail,
        warning,
    } = &node.kind
    else {
        return;
    };
    let palette = Palette::of(ui.ctx());
    let builder = UiBuilder::new()
        .accessibility_role(Role::Article)
        .accessibility_label(label.as_str());
    ui.bounded_scope(builder, |ui| {
        ui.set_width(ui.available_width());
        let align = match author {
            MessageAuthor::You => Align::Max,
            MessageAuthor::Other => Align::Min,
        };
        ui.with_layout(Layout::top_down(align), |ui| {
            ui.spacing_mut().item_spacing.y = SPACE_4;
            match author {
                MessageAuthor::You => {
                    let age = kit.motion.age;
                    let waits = detail.as_deref();
                    super::composer::sent::message(ui, &node.id, text, waits, kit, |ui, text| {
                        bubble(ui, text, age, &palette)
                    });
                }
                // A finished answer, one with a line under it, never shows the
                // dots, even when it has no text.
                MessageAuthor::Other
                    if text.is_empty() && detail.is_none() && warning.is_none() =>
                {
                    coming(ui)
                }
                // A finished answer with no text shows only its line.
                MessageAuthor::Other if text.trim().is_empty() => {}
                MessageAuthor::Other => {
                    let text = paced(ui, kit, &node.id, text);
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        if let Some(url) = markdown::show(ui, &text) {
                            kit.follow_link(&node.id, &url);
                        }
                    });
                }
            }
            for part in &node.children {
                if let ViewKind::Markdown(_) = &part.kind {
                    ui.add_space(ROWS - SPACE_4);
                    super::node(ui, part, kit);
                }
            }
            // Yours has its line beside it already.
            if let (MessageAuthor::Other, Some(detail)) = (author, detail) {
                quiet_line(ui, detail);
            }
            if let Some(warning) = warning {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = crate::theme::spacing(ui.ctx()).gap_icon;
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(ICON_SMALL, ICON_SMALL), Sense::hover());
                    icons::paint(
                        ui.painter(),
                        icons::WARNING,
                        rect,
                        palette.destructive,
                        false,
                    );
                    let warning = RichText::new(warning)
                        .size(SUPPORTING_SIZE)
                        .color(palette.destructive);
                    selection::label(ui, Label::new(warning).wrap());
                });
            }
        });
    });
    joined(ui, node, kit);
}

/// Open the room for what joined a message under its text while it
/// showed, such as the pages an answer drew on once it's done.
fn joined(ui: &Ui, node: &ViewNode, kit: &mut Kit) {
    let ViewKind::Message {
        author,
        detail,
        warning,
        ..
    } = &node.kind
    else {
        return;
    };
    // Yours has its line beside it, which takes no room.
    let under = detail.is_some() && matches!(author, MessageAuthor::Other);
    let sources = |part: &&ViewNode| matches!(part.kind, ViewKind::Markdown(_));
    let parts = node.children.iter().filter(sources).count()
        + usize::from(under)
        + usize::from(warning.is_some());
    let id = kit.id(&node.id).with("parts");
    let time = now(ui);
    let known: Option<(usize, f64)> = ui.data(|data| data.get_temp(id));
    let since = match known {
        Some((before, since)) if before == parts => since,
        // It showed with fewer parts before.
        Some(_) => time,
        None => f64::NEG_INFINITY,
    };
    if known != Some((parts, since)) {
        ui.data_mut(|data| data.insert_temp(id, (parts, since)));
    }
    kit.motion.grows |= time - since < JOINS;
}

/// As much of the answer `text` as shows now, while it streams in.
fn paced<'a>(ui: &Ui, kit: &mut Kit, node: &str, text: &'a str) -> Cow<'a, str> {
    if crate::theme::prefers_reduced_motion(ui.ctx()) {
        return Cow::Borrowed(text);
    }
    let id = kit.id(node).with("stream");
    let time = now(ui);
    let fresh = kit.motion.live && kit.motion.age.is_some();
    let mut stream: Stream = ui
        .data_mut(|data| data.remove_temp(id))
        .unwrap_or_else(|| Stream::new(text, fresh, time));
    let shown = stream.draw(text, kit.motion.live, time);
    kit.motion.grows |= stream.grows(time);
    if stream.behind() {
        ui.ctx().request_repaint();
    }
    ui.data_mut(|data| data.insert_temp(id, stream));
    shown
}

/// Your message in its bubble: a rounded message card as wide as its
/// text up to most of the column.
/// One you sent `age` seconds ago lights up as it lands. Returns where its
/// text drew, laid out as it drew.
fn bubble(
    ui: &mut Ui,
    mut text: LayoutJob,
    age: Option<f32>,
    palette: &Palette,
) -> (Pos2, Arc<Galley>) {
    let room = (ui.available_width() * BUBBLE_SHARE - 32.0).max(48.0);
    text.wrap.max_width = room;
    let wrapped = ui.painter().layout_job(text.clone());
    let text_size = vec2(wrapped.size().x.ceil().min(room), wrapped.size().y.ceil());
    let padding = vec2(16.0, 10.0);
    let (rect, _) = ui.allocate_exact_size(text_size + padding * 2.0, Sense::hover());
    let glow = age.map_or(0.0, motion::glow);
    if glow > 0.0 {
        ui.ctx().request_repaint();
    }
    let lit = |color| mix(color, palette.foreground, 0.12 * glow);
    ui.painter().rect(
        rect,
        card_radius(),
        lit(palette.muted),
        Stroke::new(HAIRLINE, lit(palette.border)),
        egui::StrokeKind::Inside,
    );
    let inner = Rect::from_min_size(rect.min + padding, text_size);
    ui.bounded_scope(
        UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            selection::label(ui, Label::new(text).wrap());
        },
    );
    (inner.min, wrapped)
}

/// Three dots that say an answer has started and more is coming, animated
/// in a wave unless reduced motion is enabled.
fn coming(ui: &mut Ui) {
    let lang = crate::common::lang(ui.ctx());
    let palette = Palette::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(32.0, 20.0), Sense::hover());
    response.widget_info(|| {
        WidgetInfo::labeled(
            Role::Status,
            true,
            lang.pick("Thinking", "Réflexion", "Pensando"),
        )
    });
    let reduced = crate::theme::prefers_reduced_motion(ui.ctx());
    let time = if reduced {
        0.0
    } else {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
        ui.input(|input| input.time) as f32
    };
    for index in 0..3 {
        let phase = (time * 4.5 - index as f32 * 0.7).sin() * 0.5 + 0.5;
        let dy = if reduced { 0.0 } else { -phase * 3.0 };
        let alpha = if reduced { 0.7 } else { 0.4 + phase * 0.5 };
        let center = pos2(
            rect.left() + 6.0 + index as f32 * 10.0,
            rect.center().y + dy,
        );
        ui.painter()
            .circle_filled(center, 3.0, palette.muted_foreground.gamma_multiply(alpha));
    }
}

/// A composer's label, its value, its send button's label and its stop
/// button's label while something is under way.
pub(super) struct ComposerParts<'a> {
    pub(super) label: &'a str,
    pub(super) value: &'a str,
    pub(super) send: &'a str,
    pub(super) stop: Option<&'a str>,
}

/// A box to write a message in: a card with the text on top and a row
/// under it of its choices and buttons, then the send or stop button.
pub(super) fn composer(ui: &mut Ui, node: &ViewNode, parts: &ComposerParts, kit: &mut Kit) {
    let palette = Palette::of(ui.ctx());
    let text_id = composer::text_id(kit.id(&node.id));
    // Another chat has a box of its own, which takes over the keyboard.
    let last_id = kit.id("composer-text");
    let last =
        ui.data_mut(|data| std::mem::replace(data.get_temp_mut_or(last_id, text_id), text_id));
    if last != text_id && ui.memory(|memory| memory.has_focus(last)) {
        ui.memory_mut(|memory| memory.request_focus(text_id));
    }
    let mut draft = Draft::load(ui, &node.id, parts.value, kit);
    let focused = ui.memory(|memory| memory.has_focus(text_id));
    draft.begin(ui, text_id, focused, kit);
    let entered = draft.entered(ui.ctx(), focused);
    let dark = ui.visuals().dark_mode;
    let stroke = if focused {
        palette.brand
    } else {
        mix(palette.border, palette.brand, draft.highlight)
    };
    let mut send = false;
    let mut stop = parts.stop.is_some() && draft.escaped(ui, text_id);
    let mut composer_focused = focused;
    // While something is under way, the box sends once it holds something
    // to send, with a quiet Stop beside Send, and otherwise stops it.
    let sends_along = draft.sends_along();
    let builder = UiBuilder::new()
        .accessibility_role(Role::Form)
        .accessibility_label(parts.label);
    ui.bounded_scope(builder, |ui| {
        let frame = Frame::new()
            .fill(mix(palette.surface, palette.brand, 0.08 * draft.highlight))
            .stroke(Stroke::new(HAIRLINE, stroke))
            .corner_radius(modal_radius())
            .inner_margin(margin(SPACE_8))
            .shadow(surface_shadow(dark))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                draft.chips(ui, kit);
                ScrollArea::vertical()
                    .id_salt((&node.id, "text"))
                    .max_height(COMPOSER_TEXT_HEIGHT)
                    .show(ui, |ui| {
                        let mut layouter = draft.layouter();
                        let starts = draft.starts_a_chat();
                        let keys = draft.keys(parts.stop.is_some());
                        let drawn = TextEdit::multiline(draft.text())
                            .id(text_id)
                            .align(Align2::LEFT_TOP)
                            .hint_text(parts.label)
                            .frame(Frame::NONE.inner_margin(margin_xy(SPACE_12, SPACE_8)))
                            .desired_rows(1)
                            .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
                            .desired_width(f32::INFINITY)
                            .layouter(&mut layouter)
                            .event_filter(keys)
                            .show(ui);
                        draft.end(ui, text_id, &drawn, kit);
                        let response = drawn.response.response.accessible_name(parts.label);
                        // Clicking the card's empty room writes in the box,
                        // and Reply in Waiting for you hands it the keyboard, as a
                        // new chat does.
                        let replying = match kit.place {
                            super::Place::Page(page) => kit.app.take_composer_focus(page),
                            _ => false,
                        };
                        if response.clicked() || replying || starts {
                            response.request_focus();
                        }
                        composer_focused = response.has_focus();
                    });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_4;
                    draft.attach_button(ui, kit);
                    // Grouped pickers and the access menu stay buttons of
                    // their own where the rest folds, and leave the send
                    // button its room. The quiet Stop keeps its own from
                    // the start, so writing moves nothing.
                    let button = crate::theme::CONTROL_HEIGHT + ui.spacing().item_spacing.x;
                    let both = parts.stop.is_some() && draft.sends_while_working();
                    let beside = if both { button } else { 0.0 };
                    let fold = ui.available_width() < FOLD_ROOM + beside && folds(&node.children);
                    let mut row = Row {
                        text: text_id,
                        typing: focused,
                        send: button + beside,
                        terse: false,
                    };
                    if fold {
                        folded(ui, node, kit);
                    }
                    for (index, child) in node.children.iter().enumerate() {
                        if stands(child) {
                            row.draw(ui, child, &node.children[index + 1..], kit);
                        } else if !fold {
                            ui.push_id(&child.id, |ui| match &child.kind {
                                ViewKind::Input { .. } => form::chip(ui, child, kit),
                                ViewKind::Button { label } if !child.children.is_empty() => {
                                    super::menu::styled_button(
                                        ui,
                                        child,
                                        label,
                                        super::menu::Look::Ghost,
                                        kit,
                                    );
                                }
                                ViewKind::Button { label } => tool_button(ui, child, label, kit),
                                ViewKind::Host(app_core::HostKind::ComposerLocation) => {
                                    kit.popup_open |=
                                        crate::location::composer_chip(ui, kit.app, &child.id);
                                }
                                _ => {}
                            });
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        match parts.stop {
                            Some(label) if !sends_along => {
                                let button = Btn::icon_only(icons::STOP, label)
                                    .solid()
                                    .variant(Variant::Default)
                                    .show(ui);
                                // The second click of a double click on Send
                                // lands here once the box is empty.
                                stop |= button.clicked() && !button.double_clicked();
                            }
                            quiet => {
                                let ready = draft.ready();
                                let pressed = Btn::icon_only(icons::SEND, parts.send)
                                    .variant(Variant::Default)
                                    .enabled(ready)
                                    .show(ui)
                                    .clicked();
                                send = ready && (pressed || entered);
                                if let Some(label) = quiet {
                                    let button = Btn::icon_only(icons::STOP, label).solid().quiet();
                                    stop |= button.show(ui).clicked();
                                }
                            }
                        }
                    });
                });
            });
        if composer_focused {
            crate::toasts::in_composer(ui.ctx());
        }
        draft.menu(ui, text_id, frame.response.rect, kit);
        if focused {
            ui.painter().rect_stroke(
                frame.response.rect.expand(1.5),
                crate::theme::focus_halo_radius(modal_radius()),
                Stroke::new(3.0, palette.brand.gamma_multiply(0.3)),
                egui::StrokeKind::Middle,
            );
        }
    });
    if stop {
        kit.events.push(PluginEvent::Pressed(node.id.clone()));
    }
    if send {
        let mut fields = vec![Field {
            node: node.id.clone(),
            value: InputValue::Multiline(draft.send(ui.ctx(), kit.app)),
        }];
        let mut whole = true;
        form::inputs(ui, node, kit, &mut fields, &mut whole);
        kit.events.push(PluginEvent::Submitted(Submission {
            node: node.id.clone(),
            fields,
        }));
        // An Enter that waited leaves the keyboard where you took it.
        if focused || !entered {
            ui.memory_mut(|memory| memory.request_focus(text_id));
        }
    }
    draft.store(ui);
}

/// Whether a narrow composer folds the `children` that don't stand on their
/// own into one menu. A lone button has nothing to share it with.
fn folds(children: &[ViewNode]) -> bool {
    let mut rest = children.iter().filter(|child| !stands(child));
    match (rest.next(), rest.next()) {
        (None, _) => false,
        (Some(only), None) => {
            !matches!(only.kind, ViewKind::Button { .. }) || !only.children.is_empty()
        }
        _ => true,
    }
}

/// Whether `child` stays a button of its own in a composer whose other
/// children fold into one menu.
fn stands(child: &ViewNode) -> bool {
    matches!(
        child.kind,
        ViewKind::GroupedPicker { .. } | ViewKind::Host(app_core::HostKind::OrbCapabilities(_))
    )
}

/// The row under a composer's text, as its buttons share it.
struct Row {
    /// The message box.
    text: egui::Id,
    /// The message box had the keyboard as the frame began.
    typing: bool,
    /// The room the send button takes at the row's end, with Stop beside
    /// it.
    send: f32,
    /// The access menu shrank to its icon.
    terse: bool,
}

impl Row {
    /// Draw `child`, which [`stands`], before `after`. The pickers in
    /// `after` keep room for a short name each, so the access menu gives
    /// up its words before they give up more of theirs.
    fn draw(&mut self, ui: &mut Ui, child: &ViewNode, after: &[ViewNode], kit: &mut Kit) {
        let room = ui.available_width() - self.send;
        ui.push_id(&child.id, |ui| match &child.kind {
            ViewKind::Host(app_core::HostKind::OrbCapabilities(orb)) => {
                let kept: f32 = after
                    .iter()
                    .filter(|child| matches!(child.kind, ViewKind::GroupedPicker { .. }))
                    .map(|child| {
                        super::grouped_picker::least(ui, child) + ui.spacing().item_spacing.x
                    })
                    .sum();
                let composed = super::access::Composed {
                    text: self.text,
                    typing: self.typing,
                    room: room - kept,
                };
                self.terse |= super::access::in_composer(ui, &child.id, orb, kit, &composed);
            }
            _ => {
                let composed = super::grouped_picker::Composed {
                    text: self.text,
                    typing: self.typing,
                    room,
                    terse: self.terse,
                };
                super::grouped_picker::in_composer(ui, child, kit, &composed);
            }
        });
    }
}

/// A composer narrower than this folds its choices and buttons into one
/// menu, as in a side panel.
const FOLD_ROOM: f32 = 400.0;

/// A composer's choices and buttons, but not the ones that [`stands`]
/// names, folded into one menu, named More:
/// each choice's options under its name, with a check on the chosen one,
/// each button's menu under its name, and each other button as an item.
fn folded(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    let lang = crate::common::lang(ui.ctx());
    let trigger = Btn::icon_only(icons::MORE, lang.pick("More", "Plus", "Más"))
        .variant(Variant::Ghost)
        .size(Size::Sm)
        .show(ui);
    ui.ctx().accesskit_node_builder(trigger.id, |builder| {
        builder.set_has_popup(egui::accesskit::HasPopup::Menu);
    });
    let mut events = Vec::new();
    egui::Popup::menu(&trigger)
        .frame(popover_frame(ui.ctx()))
        .align(egui::RectAlign::TOP_START)
        .gap(SPACE_4)
        .show(|ui| {
            ui.set_min_width(220.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            let children = node.children.iter().filter(|child| !stands(child));
            for (index, child) in children.enumerate() {
                if index > 0 {
                    crate::common::menu_separator(ui);
                }
                ui.push_id(&child.id, |ui| match &child.kind {
                    ViewKind::Input {
                        label,
                        value,
                        choices,
                    } => {
                        crate::common::menu_label(ui, label);
                        let chosen = match value {
                            InputValue::Choice(chosen) => chosen.as_deref(),
                            _ => None,
                        };
                        for choice in choices {
                            let checked = chosen == Some(choice.id.as_str());
                            let item = crate::common::menu_item(
                                ui,
                                None,
                                &choice.label,
                                None,
                                checked,
                                true,
                            );
                            if item.clicked() {
                                if !checked {
                                    events.push(PluginEvent::Changed(Field {
                                        node: child.id.clone(),
                                        value: InputValue::Choice(Some(choice.id.clone())),
                                    }));
                                }
                                ui.close();
                            }
                        }
                    }
                    ViewKind::Host(app_core::HostKind::ComposerLocation) => {
                        let menu = kit.app.composer_move_menu();
                        let platform = kit.app.platform();
                        crate::common::menu_label(
                            ui,
                            lang.pick("Run on", "Exécuter sur", "Ejecutar en"),
                        );
                        for place in &menu.places {
                            let checked = place.current;
                            let enabled = match place.unavailable {
                                Some(app_core::PlaceUnavailable::NeedsPlan) => true,
                                Some(_) => false,
                                None => !place.current,
                            };
                            let detail = place.unavailable.map(|reason| reason.label_in(lang));
                            let label = place.location.name_in(platform, lang);
                            let item = crate::common::menu_item(
                                ui, None, &label, detail, checked, enabled,
                            );
                            if item.clicked() {
                                if place.unavailable == Some(app_core::PlaceUnavailable::NeedsPlan)
                                {
                                    kit.app
                                        .open_settings_at(app_core::settings_section::SYNC_ACCOUNT);
                                } else {
                                    let _ = kit.app.pick_composer_place(&place.location.id());
                                }
                                ui.close();
                            }
                        }
                    }
                    ViewKind::Button { label } => {
                        let menu = child
                            .children
                            .first()
                            .filter(|menu| matches!(menu.kind, ViewKind::Menu { .. }));
                        let Some(menu) = menu else {
                            let item = crate::common::menu_item(ui, None, label, None, false, true);
                            if item.clicked() {
                                events.push(PluginEvent::Pressed(child.id.clone()));
                                ui.close();
                            }
                            return;
                        };
                        crate::common::menu_label(ui, label);
                        for entry in &menu.children {
                            match &entry.kind {
                                ViewKind::MenuItem { label, enabled } => {
                                    let item = crate::common::menu_item(
                                        ui, None, label, None, false, *enabled,
                                    );
                                    if item.clicked() {
                                        events.push(PluginEvent::Chosen(entry.id.clone()));
                                        ui.close();
                                    }
                                }
                                ViewKind::Separator => crate::common::menu_separator(ui),
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                });
            }
        });
    kit.events.extend(events);
}

/// A button in a composer's row, such as one that attaches a file: small,
/// with no fill until you point at it.
fn tool_button(ui: &mut Ui, node: &ViewNode, label: &str, kit: &mut Kit) {
    let pressed = Btn::new(label)
        .variant(Variant::Ghost)
        .size(Size::Sm)
        .show(ui)
        .clicked();
    if pressed {
        kit.events.push(PluginEvent::Pressed(node.id.clone()));
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use app_core::{ActivityState, App, MessageAuthor, ViewKind, ViewNode, i18n::Lang};
    use egui::{Id, Vec2, accesskit::Role, vec2};
    use egui_kittest::{
        Harness,
        kittest::{NodeT, Queryable},
    };

    use super::super::{Kit, Place};

    fn leaf(id: &str, kind: ViewKind) -> ViewNode {
        ViewNode {
            id: id.to_owned(),
            icon: None,
            kind,
            children: Vec::new(),
        }
    }

    fn message(id: &str, author: MessageAuthor, text: &str) -> ViewNode {
        leaf(
            id,
            ViewKind::Message {
                author,
                label: id.to_owned(),
                text: text.to_owned(),
                detail: None,
                warning: None,
            },
        )
    }

    const DETAILS: &str = "Claude Opus 5.6 \u{b7} 42 s \u{b7} 14:05";

    /// The answer `message` once its turn ended, with the `sources` it
    /// drew on.
    fn ended(mut message: ViewNode, sources: &[&str]) -> ViewNode {
        for sources in sources {
            let id = format!("{}-sources", message.id);
            message
                .children
                .push(leaf(&id, ViewKind::Markdown((*sources).to_owned())));
        }
        let id = format!("{}-details", message.id);
        message
            .children
            .push(leaf(&id, ViewKind::Text(DETAILS.to_owned())));
        message
    }

    /// Two turns that ended, each with an answer in Markdown.
    fn answered() -> ViewNode {
        let mut node = chat(0);
        let rows = vec![
            message("you1", MessageAuthor::You, "What grows in shade?"),
            ended(
                message("first", MessageAuthor::Other, "**Mint** does."),
                &[],
            ),
            message("you2", MessageAuthor::You, "And in the sun?"),
            ended(
                message("second", MessageAuthor::Other, "*Basil* and `thyme`."),
                &["Sources\n\n- [Herbs](https://example.com/herbs)"],
            ),
        ];
        node.children.splice(0..0, rows);
        node
    }

    /// The Copy buttons, top to bottom.
    fn copies(harness: &Harness<'_>) -> Vec<egui::Rect> {
        harness
            .query_all_by_role_and_label(Role::Button, "Copy")
            .map(|button| button.rect())
            .collect()
    }

    /// What the last frame painted inside `rect`: each text there, and how
    /// strong its ink is. A glyph from the icon font is one too.
    fn painted(harness: &Harness<'_>, rect: egui::Rect) -> Vec<(String, u8)> {
        fn texts(shape: &egui::Shape, rect: egui::Rect, found: &mut Vec<(String, u8)>) {
            match shape {
                egui::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| texts(shape, rect, found));
                }
                egui::Shape::Text(text) => {
                    let drawn = text.galley.rect.translate(text.pos.to_vec2());
                    if rect.contains(drawn.center()) {
                        let ink = text.override_text_color.unwrap_or(text.fallback_color);
                        let ink = ink.gamma_multiply(text.opacity_factor);
                        found.push((text.galley.text().to_owned(), ink.a()));
                    }
                }
                _ => {}
            }
        }
        let mut found = Vec::new();
        for clipped in &harness.output().shapes {
            texts(&clipped.shape, rect, &mut found);
        }
        found
    }

    /// Whether the footer whose button is at `button` paints anything, and
    /// whether its details show.
    fn footer(harness: &Harness<'_>, button: egui::Rect) -> (bool, bool) {
        let strip = button.with_max_x(button.right() + 400.0);
        let details = painted(harness, strip)
            .iter()
            .any(|(text, _)| text == DETAILS);
        (inked(harness, button), details)
    }

    /// Whether the last frame painted a glyph inside `button`.
    fn inked(harness: &Harness<'_>, button: egui::Rect) -> bool {
        fn any(shape: &egui::Shape, rect: egui::Rect) -> bool {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().any(|shape| any(shape, rect)),
                egui::Shape::Noop => false,
                shape => {
                    let drawn = shape.visual_bounding_rect();
                    drawn.is_positive() && rect.expand(1.0).contains_rect(drawn)
                }
            }
        }
        let shapes = &harness.output().shapes;
        shapes.iter().any(|clipped| any(&clipped.shape, button))
    }

    /// A chat long enough to scroll, with a composer under it.
    fn chat(messages: usize) -> ViewNode {
        let mut children: Vec<ViewNode> = (0..messages)
            .map(|n| {
                let author = if n % 2 == 0 {
                    MessageAuthor::You
                } else {
                    MessageAuthor::Other
                };
                message(
                    &format!("m{n}"),
                    author,
                    "Rust 1.100 stabilizes the never type and the core Allocator trait.\n\n\
                     Sources\n\n- [Announcing Rust 1.100.1](https://blog.rust-lang.org/) · blog.rust-lang.org",
                )
            })
            .collect();
        children.push(leaf(
            "composer",
            ViewKind::Composer {
                label: "Message Noura".into(),
                value: String::new(),
                send: "Send".into(),
                stop: None,
            },
        ));
        ViewNode {
            id: "chat".into(),
            icon: None,
            kind: ViewKind::Conversation {
                label: "Chat".into(),
            },
            children,
        }
    }

    /// The top of the message `id` on screen.
    fn top<S>(harness: &Harness<'_, S>, id: &str) -> f32 {
        harness
            .get_by_role_and_label(Role::Article, id)
            .rect()
            .top()
    }

    /// Draw `view` as the AI page draws a conversation, in a harness
    /// the size of a small window.
    fn harness(view: Rc<RefCell<ViewNode>>) -> (tempfile::TempDir, Harness<'static>) {
        harness_sized(view, vec2(900.0, 600.0))
    }

    /// [`harness`] in a window of `size`, on a screen with two pixels to a
    /// point that draws 120 frames a second.
    fn harness_sized(
        view: Rc<RefCell<ViewNode>>,
        size: Vec2,
    ) -> (tempfile::TempDir, Harness<'static>) {
        harness_with(view, Harness::builder().with_step_dt(1.0 / 120.0), size)
    }

    /// [`harness_sized`], drawn on the GPU at 60 frames a second.
    fn filmed(view: Rc<RefCell<ViewNode>>, size: Vec2) -> (tempfile::TempDir, Harness<'static>) {
        let builder = Harness::builder().with_step_dt(1.0 / 60.0).wgpu();
        harness_with(view, builder, size)
    }

    fn harness_with(
        view: Rc<RefCell<ViewNode>>,
        builder: egui_kittest::HarnessBuilder<()>,
        size: Vec2,
    ) -> (tempfile::TempDir, Harness<'static>) {
        let (app_data, page) = page(view);
        let harness = builder
            .with_size(size)
            .with_pixels_per_point(2.0)
            .with_max_steps(240)
            .build_ui(page);
        (app_data, harness)
    }

    /// What draws `view` as the AI page does.
    fn page(view: Rc<RefCell<ViewNode>>) -> (tempfile::TempDir, impl FnMut(&mut egui::Ui)) {
        let app_data = tempfile::tempdir().unwrap();
        let app = Rc::new(RefCell::new(App::launch(app_data.path())));
        (app_data, page_of(app, view))
    }

    /// [`page`] in the app `app`.
    fn page_of(
        app: Rc<RefCell<App>>,
        view: Rc<RefCell<ViewNode>>,
    ) -> impl FnMut(&mut egui::Ui) + 'static {
        let mut themed = false;
        move |ui: &mut egui::Ui| {
            let mut app = app.borrow_mut();
            if !themed {
                crate::theme::install(ui.ctx());
                themed = true;
            }
            let mut kit = Kit {
                object: None,
                acts: 0,
                redraws: 0,
                window: Id::unique("window"),
                place: Place::Page("chat"),
                view: None,
                app: &mut app,
                events: Vec::new(),
                overs: Vec::new(),
                moves: Vec::new(),
                link_to_confirm: None,
                entered: false,
                depth: 0,
                inline: false,
                page_heading: false,
                page_period: false,
                quiet: false,
                side: false,
                anchors: Vec::new(),
                popup_open: false,
                in_popover: false,
                in_column: false,
                motion: super::Motion::default(),
                ends: true,
                bottom: 0.0,
                panel_name: String::new(),
                in_row: false,
                leading: None,
                settings_list: false,
                in_settings_row: false,
            };
            let node = view.borrow().clone();
            let page = crate::theme::Palette::of(ui.ctx()).background;
            ui.painter().rect_filled(ui.clip_rect(), 0.0, page);
            super::conversation(ui, &node, "Chat", &mut kit);
        }
    }

    /// A page on its own, without the accessibility tree a [`Harness`]
    /// keeps. The app has none either until something on the computer asks
    /// for it, such as a screen reader.
    struct Plain {
        ctx: egui::Context,
        draw: Box<dyn FnMut(&mut egui::Ui)>,
        time: f64,
        size: Vec2,
        _app_data: tempfile::TempDir,
    }

    impl Plain {
        fn new(view: Rc<RefCell<ViewNode>>, size: Vec2) -> Self {
            let (app_data, draw) = page(view);
            Self {
                ctx: egui::Context::default(),
                draw: Box::new(draw),
                time: 0.0,
                size,
                _app_data: app_data,
            }
        }

        /// Draw the next of 120 frames a second.
        fn step(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
            self.time += 1.0 / 120.0;
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
                time: Some(self.time),
                predicted_dt: 1.0 / 120.0,
                events,
                ..Default::default()
            };
            let viewport = input.viewports.entry(egui::ViewportId::ROOT).or_default();
            viewport.native_pixels_per_point = Some(2.0);
            let draw = &mut self.draw;
            let mut output = self.ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| draw(ui));
            });
            output.textures_delta.clear();
            output
        }
    }

    /// The trackpad moves the messages by `delta`.
    fn wheel(delta: f32) -> egui::Event {
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, delta),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Trackpad,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Two fingers on the trackpad move the messages by `delta` a frame
    /// for `frames` frames, then lift.
    fn swipe(harness: &mut Harness<'_>, delta: f32, frames: usize) {
        let mut send = |phase, delta| {
            harness.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, delta),
                phase,
                source: egui::MouseWheelSource::Trackpad,
                modifiers: egui::Modifiers::NONE,
            });
            harness.step();
        };
        send(egui::TouchPhase::Start, 0.0);
        for _ in 0..frames {
            send(egui::TouchPhase::Move, delta);
        }
        send(egui::TouchPhase::End, 0.0);
    }

    /// Where the message `id` sits as egui stops drawing, then over the
    /// frames anything else would ask for, such as the caret blinking.
    fn settled<S>(harness: &mut Harness<'_, S>, id: &str) -> Vec<f32> {
        harness.run();
        let mut seen = vec![top(harness, id)];
        for _ in 0..5 {
            harness.step();
            seen.push(top(harness, id));
        }
        seen
    }

    #[test]
    fn a_chat_kept_to_its_end_makes_room_for_a_message_and_rests() {
        let view = Rc::new(RefCell::new(chat(12)));
        let (_app_data, mut harness) = harness(view.clone());
        let before = settled(&mut harness, "m11");
        assert!(
            before.windows(2).all(|pair| pair[0] == pair[1]),
            "{before:?}"
        );

        // A new message: the earlier ones move up for it, and stay.
        *view.borrow_mut() = chat(13);
        let after = settled(&mut harness, "m11");
        assert!(
            after[0] < before[0],
            "the column moved up: {before:?} {after:?}"
        );
        assert!(after.windows(2).all(|pair| pair[0] == pair[1]), "{after:?}");
    }

    /// An answer with each kind of block a list, a quote and a table lay
    /// out against the room that's left.
    const ANSWER: &str = "Here is a plan:\n\n\
        1. **Tomatoes** in a warm spot\n\
        2. *Basil* beside them, see [a guide](https://example.com/basil)\n\
        3. `Thyme` in dry soil\n\n\
        > Water in the morning.\n\n\
        | Plant | Pot |\n|---|---|\n| Thyme | 15 cm |\n| Basil | 20 cm |\n\n\
        ## Next steps\n\nCheck the soil, then plant after the last frost.";

    /// [`ANSWER`] in French.
    const ANSWER_FR: &str = "Voici un plan\u{a0}:\n\n\
        1. **Tomates** dans un endroit chaud\n\
        2. *Basilic* à côté, voir [un guide](https://example.com/basil)\n\
        3. `Thym` en sol sec\n\n\
        > Arrosez le matin.\n\n\
        | Plante | Pot |\n|---|---|\n| Thym | 15 cm |\n| Basilic | 20 cm |\n\n\
        ## Étapes suivantes\n\nVérifiez le sol, puis plantez après le dernier gel.";

    #[test]
    fn a_finished_chat_stays_still_at_any_window_height() {
        // A window's height decides whether the end of the chat falls on a
        // whole point or between two.
        for height in [500.0, 500.5, 501.0, 501.5] {
            let mut node = chat(2);
            node.children
                .insert(2, message("answer", MessageAuthor::Other, ANSWER));
            node.children
                .insert(3, message("last", MessageAuthor::Other, ANSWER));
            let view = Rc::new(RefCell::new(node));
            let (_app_data, mut harness) = harness_sized(view, vec2(460.0, height));
            for _ in 0..3 {
                harness.step();
            }
            let seen: Vec<(f32, f32)> = (0..12)
                .map(|_| {
                    harness.step();
                    (top(&harness, "m0"), top(&harness, "last"))
                })
                .collect();
            assert!(
                seen.windows(2).all(|pair| pair[0] == pair[1]),
                "at {height} points the text moves: {seen:?}"
            );
        }
    }

    #[test]
    fn a_chat_scrolls_as_one_piece() {
        let mut node = chat(2);
        for n in 0..4 {
            let answer = message(&format!("answer{n}"), MessageAuthor::Other, ANSWER);
            node.children.insert(2, answer);
        }
        let view = Rc::new(RefCell::new(node));
        let (_app_data, mut harness) = harness_sized(view, vec2(460.0, 500.0));
        harness.run();
        harness.hover_at(egui::pos2(230.0, 200.0));
        // How far each block sits from the one before it.
        let gaps = |harness: &Harness<'_>| -> Vec<f32> {
            let mut tops: Vec<f32> = harness
                .query_all_by_role(Role::Label)
                .map(|label| label.rect().top())
                .collect();
            tops.sort_by(f32::total_cmp);
            tops.windows(2).map(|pair| pair[1] - pair[0]).collect()
        };
        let still = gaps(&harness);
        for frame in 0..40 {
            swipe(&mut harness, 1.3, 1);
            assert_eq!(gaps(&harness), still, "frame {frame}");
        }
    }

    /// A chat of `count` numbered messages, scrolled to its end, in a
    /// window 900 by 600.
    fn numbered(count: usize) -> (tempfile::TempDir, Harness<'static>) {
        let mut node = chat(0);
        for n in 0..count {
            let text = format!("Answer {n} starts.\n\nAnswer {n} ends.");
            let answer = message(&format!("m{n}"), MessageAuthor::Other, &text);
            node.children.insert(n, answer);
        }
        let (app_data, mut harness) = harness(Rc::new(RefCell::new(node)));
        harness.run();
        (app_data, harness)
    }

    /// Press the pointer at the end of the label `text`, then drag it to
    /// `to`.
    fn drag_from(harness: &mut Harness<'_>, text: &str, to: egui::Pos2) {
        let label = harness.get_by_role_and_label(Role::Label, text).rect();
        let from = label.right_center() - vec2(1.0, 0.0);
        harness.hover_at(from);
        harness.step();
        harness.drag_at(from);
        harness.step();
        harness.hover_at(from + (to - from) * 0.5);
        harness.step();
        harness.hover_at(to);
        harness.step();
    }

    /// What Copy copies.
    fn copied(harness: &mut Harness<'_>) -> String {
        harness.event(egui::Event::Copy);
        harness.step();
        sent(harness).unwrap_or_default()
    }

    #[test]
    fn a_drag_past_the_top_scrolls_up_and_selects_on() {
        let (_app_data, mut harness) = numbered(30);
        let start = top(&harness, "m0");
        assert!(start < -600.0, "the chat opens at its end: {start}");
        let above = egui::pos2(200.0, -10.0);
        drag_from(&mut harness, "Answer 28 ends.", above);
        let mut last = top(&harness, "m0");
        for frame in 0..600 {
            harness.step();
            let now = top(&harness, "m0");
            assert!(now >= last, "frame {frame} went back: {last} to {now}");
            last = now;
        }
        assert!(last > 0.0, "the first message shows: {last}");
        harness.drop_at(above);
        harness.step();

        let copied = copied(&mut harness);
        assert!(copied.starts_with("Answer 0 starts."), "{copied}");
        assert!(copied.ends_with("Answer 28 ends."), "{copied}");
        for n in 0..28 {
            assert!(copied.contains(&format!("Answer {n} ends.")), "{copied}");
        }
    }

    #[test]
    fn a_drag_past_the_top_selects_no_more_than_it_reached() {
        let (_app_data, mut harness) = numbered(60);
        let above = egui::pos2(200.0, -10.0);
        drag_from(&mut harness, "Answer 58 ends.", above);
        for _ in 0..60 {
            harness.step();
        }
        harness.drop_at(above);
        harness.step();
        let reached = (0..60)
            .find(|n| top(&harness, &format!("m{n}")) > -40.0)
            .unwrap();
        assert!((5..50).contains(&reached), "it stopped midway: {reached}");
        let copied = copied(&mut harness);
        assert!(
            !copied.contains(&format!("Answer {} starts.", reached - 1)),
            "from {reached}: {copied}"
        );
        assert!(copied.contains(&format!("Answer {} ends.", reached + 1)));

        // Letting go ends the scrolling.
        let rest = top(&harness, "m0");
        for _ in 0..10 {
            harness.step();
        }
        assert_eq!(top(&harness, "m0"), rest);
    }

    #[test]
    fn a_drag_past_the_bottom_scrolls_down_and_selects_on() {
        let (_app_data, mut harness) = numbered(30);
        harness.hover_at(egui::pos2(450.0, 200.0));
        swipe(&mut harness, 60.0, 60);
        harness.run();
        assert!(top(&harness, "m0") > 0.0);
        let below = egui::pos2(200.0, 590.0);
        drag_from(&mut harness, "Answer 1 starts.", below);
        for _ in 0..600 {
            harness.step();
        }
        harness.drop_at(below);
        harness.step();
        let copied = copied(&mut harness);
        assert!(copied.contains("Answer 1 ends."), "{copied}");
        assert!(copied.ends_with("Answer 29 ends."), "{copied}");
        assert!(!copied.contains("Answer 0"), "{copied}");
    }

    #[test]
    fn selected_text_stays_selected_when_it_scrolls_out_of_view() {
        let (_app_data, mut harness) = numbered(60);
        let label = harness
            .get_by_role_and_label(Role::Label, "Answer 57 starts.")
            .rect();
        drag_from(&mut harness, "Answer 58 ends.", label.left_center());
        harness.drop_at(label.left_center());
        harness.step();
        harness.hover_at(egui::pos2(450.0, 300.0));
        swipe(&mut harness, 60.0, 40);
        harness.run();
        assert!(top(&harness, "m57") > 700.0, "it's out of view");
        let copied = copied(&mut harness);
        assert!(copied.starts_with("Answer 57 starts."), "{copied}");
        assert!(copied.ends_with("Answer 58 ends."), "{copied}");
    }

    #[test]
    fn a_selection_copies_the_same_whether_or_not_it_had_to_scroll() {
        let copy_all = |height: f32| {
            let mut node = chat(2);
            let code = format!("{ANSWER}\n\n```\nlet pots = 2;\n```\n\nThat is all.");
            for (n, text) in [ANSWER, &code].into_iter().enumerate() {
                let answer = message(&format!("answer{n}"), MessageAuthor::Other, text);
                node.children.insert(2 + n, answer);
            }
            let view = Rc::new(RefCell::new(node));
            let (_app_data, mut harness) = harness_sized(view, vec2(460.0, height));
            harness.run();
            let above = egui::pos2(60.0, -10.0);
            drag_from(&mut harness, "That is all.", above);
            for _ in 0..400 {
                harness.step();
            }
            assert!(top(&harness, "m0") > 0.0, "all of it scrolled by");
            harness.drop_at(above);
            harness.step();
            copied(&mut harness)
        };
        let whole = copy_all(3000.0);
        for part in ["never type", "Thyme", "20 cm", "let pots = 2;", "a guide"] {
            assert!(whole.contains(part), "{part}: {whole}");
        }
        assert_eq!(copy_all(400.0), whole);
    }

    #[test]
    fn a_drag_scrolls_up_and_selects_on_while_an_answer_comes_in() {
        let live = |words: usize| {
            let mut node = chat(0);
            for n in 0..30 {
                let text = format!("Answer {n} starts.\n\nAnswer {n} ends.");
                let answer = message(&format!("m{n}"), MessageAuthor::Other, &text);
                node.children.insert(n, answer);
            }
            let text = "word ".repeat(words);
            let answer = message("m30", MessageAuthor::Other, text.trim_end());
            node.children.insert(30, answer);
            let working = ViewKind::Activity {
                title: "Working".into(),
                state: ActivityState::Running,
            };
            node.children.insert(31, leaf("status", working));
            node
        };
        let view = Rc::new(RefCell::new(live(1)));
        let (_app_data, mut harness) = harness(view.clone());
        for _ in 0..30 {
            harness.step();
        }
        let above = egui::pos2(200.0, -10.0);
        drag_from(&mut harness, "Answer 28 ends.", above);
        for frame in 0..400 {
            *view.borrow_mut() = live(1 + frame);
            harness.step();
        }
        assert!(top(&harness, "m0") > 0.0, "it scrolled to the start");
        harness.drop_at(above);
        harness.step();
        let copied = copied(&mut harness);
        assert!(copied.starts_with("Answer 0 starts."), "{copied}");
        assert!(copied.ends_with("Answer 28 ends."), "{copied}");
    }

    #[test]
    fn selecting_a_line_away_from_the_edges_scrolls_nothing() {
        let (_app_data, mut harness) = numbered(30);
        let before = top(&harness, "m0");
        let middle = harness
            .get_by_role_and_label(Role::Label, "Answer 26 starts.")
            .rect();
        drag_from(&mut harness, "Answer 26 starts.", middle.left_center());
        for _ in 0..30 {
            harness.step();
        }
        assert_eq!(top(&harness, "m0"), before);
    }

    #[test]
    fn scroll_to_end_shows_the_end_at_once_and_then_rests() {
        let view = Rc::new(RefCell::new(chat(12)));
        let (_app_data, mut harness) = harness_sized(view, vec2(900.0, 600.0));
        harness.run();
        let end = top(&harness, "m11");
        harness.hover_at(egui::pos2(450.0, 200.0));
        swipe(&mut harness, 30.0, 20);
        harness.run();
        assert!(top(&harness, "m11") > end + 300.0, "scrolled up");

        harness
            .get_by_role_and_label(Role::Button, "Scroll to end")
            .click();
        // The click lands in one frame, and the next draws the end.
        harness.step();
        harness.step();
        assert_eq!(top(&harness, "m11"), end);
        // Nothing keeps moving under it, so scrolling up from here starts
        // from the end.
        for _ in 0..30 {
            harness.step();
        }
        swipe(&mut harness, 10.0, 1);
        assert_eq!(top(&harness, "m11"), end + 10.0);
    }

    #[test]
    fn the_end_stays_above_the_message_box_as_it_grows() {
        let view = Rc::new(RefCell::new(chat(12)));
        let (_app_data, mut harness) = harness_sized(view, vec2(900.0, 600.0));
        harness.run();
        let end = top(&harness, "m11");
        harness
            .get_by_role_and_label(Role::MultilineTextInput, "Message Noura")
            .focus();
        harness.step();
        harness
            .get_by_role_and_label(Role::MultilineTextInput, "Message Noura")
            .type_text("one\ntwo\nthree\nfour\nfive\nsix");
        let seen: Vec<f32> = (0..12)
            .map(|_| {
                harness.step();
                top(&harness, "m11")
            })
            .collect();
        let last = seen[11];
        assert!(last < end - 40.0, "the box grew: {end} {seen:?}");
        // It goes from the old end to the new one, with no frame between.
        assert!(
            seen.iter().all(|at| *at == end || *at == last),
            "{end} {seen:?}"
        );
    }

    #[test]
    fn another_chat_opens_at_its_end() {
        let view = Rc::new(RefCell::new(chat(12)));
        let (_app_data, mut harness) = harness_sized(view.clone(), vec2(900.0, 600.0));
        harness.run();
        let mut other = chat(30);
        for child in &mut other.children {
            child.id = format!("other-{}", child.id);
        }
        *view.borrow_mut() = other;
        harness.step();
        let first = top(&harness, "m29");
        assert!((0.0..600.0).contains(&first), "{first}");
        let rest = settled(&mut harness, "m29");
        assert!(rest.iter().all(|at| *at == first), "{first} {rest:?}");
        // Scrolling up right away moves from the end.
        harness.hover_at(egui::pos2(450.0, 200.0));
        swipe(&mut harness, 10.0, 1);
        assert_eq!(top(&harness, "m29"), first + 10.0);
    }

    fn step(id: &str, words: &str, state: ActivityState, children: Vec<ViewNode>) -> ViewNode {
        ViewNode {
            id: id.to_owned(),
            icon: None,
            kind: ViewKind::Activity {
                title: words.replace('|', "\u{2002}"),
                state,
            },
            children,
        }
    }

    /// A run from your message to its answer, as the Chat page draws it:
    /// when each change comes, in seconds, and what follows the first
    /// messages from then on.
    fn run() -> Vec<(f64, Vec<ViewNode>)> {
        run_in(Lang::En)
    }

    /// [`run`] in `lang`, worded as `app-core` words it.
    fn run_in(lang: Lang) -> Vec<(f64, Vec<ViewNode>)> {
        use ActivityState::{Done, Running};
        let say = |en: &'static str, fr: &'static str| match lang {
            Lang::Fr => fr,
            _ => en,
        };
        let question = say(
            "When can I plant tomatoes?",
            "Quand planter les tomates\u{a0}?",
        );
        let whole = say(ANSWER, ANSWER_FR);
        let searched = say(
            "Searched|the web for \u{201c}frost dates\u{201d}",
            "Recherche web :|«\u{a0}dates de gel\u{a0}»",
        );
        let you = || message("ask", MessageAuthor::You, question);
        let thought = || {
            let text = say(
                "I need the frost dates for the garden, then the plan.",
                "Il me faut les dates de gel pour le jardin, puis le plan.",
            );
            vec![leaf("thought-text", ViewKind::Markdown(text.into()))]
        };
        let thinking = |words: &str| step("thought", words, Running, thought());
        let found = |words: &str, more: Vec<ViewNode>| {
            let mut steps = vec![step(
                "thought-1",
                say("Thought", "Réflexion"),
                Done,
                thought(),
            )];
            steps.extend(more);
            step("thought", words, Done, steps)
        };
        let web = || step("c1", searched, Done, vec![]);
        let read = || {
            step(
                "c2",
                say("Read|Garden/Beds.md", "Lu :|Jardin/Planches.md"),
                Done,
                vec![],
            )
        };
        let answer = |text: &str| message("answer", MessageAuthor::Other, text);
        let mut run = vec![
            (0.2, vec![you()]),
            (
                0.3,
                vec![
                    you(),
                    step("thought", say("Thinking", "Réflexion"), Running, vec![]),
                ],
            ),
            (
                1.0,
                vec![
                    you(),
                    thinking(say(
                        "Thinking \u{b7} Checking the dates",
                        "Réflexion \u{b7} Vérification des dates",
                    )),
                ],
            ),
            (
                2.0,
                vec![
                    you(),
                    found(
                        say(
                            "Thought \u{b7} Checking the dates",
                            "Réflexion \u{b7} Vérification des dates",
                        ),
                        vec![],
                    ),
                    step(
                        "live-c1",
                        say("Searching the web", "Recherche sur le web"),
                        Running,
                        vec![],
                    ),
                ],
            ),
            (
                3.2,
                vec![
                    you(),
                    found(searched, vec![web()]),
                    step(
                        "live-c2",
                        say("Reading Garden/Beds.md", "Lecture de Jardin/Planches.md"),
                        Running,
                        vec![],
                    ),
                ],
            ),
            (
                4.2,
                vec![
                    you(),
                    found(
                        say(
                            "Searched|the web \u{b7} Read|1 file",
                            "Recherche web effectuée \u{b7} Lu :|1 fichier",
                        ),
                        vec![web(), read()],
                    ),
                    step("live-2", say("Thinking", "Réflexion"), Running, vec![]),
                ],
            ),
        ];
        let mut at = 5.0;
        for end in (24..whole.len()).step_by(24).chain([whole.len()]) {
            let mut nodes = run[5].1.clone();
            nodes.insert(2, answer(&whole[..whole.floor_char_boundary(end)]));
            nodes[3] = step("live-3", say("Working", "En cours"), Running, vec![]);
            run.push((at, nodes));
            at += 0.15;
        }
        let mut nodes = run.last().unwrap().1.clone();
        nodes.pop();
        let written = nodes.pop().unwrap();
        nodes.push(ended(written, &[]));
        run.push((at + 0.2, nodes));
        run
    }

    /// `run` as it stands `at` seconds in, after two older messages.
    fn standing(run: &[(f64, Vec<ViewNode>)], at: f64) -> ViewNode {
        let mut node = chat(2);
        if let Some((_, nodes)) = run.iter().rev().find(|(from, _)| *from <= at) {
            let composer = node.children.pop().unwrap();
            node.children.extend(nodes.iter().cloned());
            node.children.push(composer);
        }
        node
    }

    /// The step under way stays where it is while the answer above it
    /// streams in, and what's above glides: nothing steps back or jumps.
    #[test]
    fn a_run_moves_the_messages_smoothly() {
        let run = run();
        let view = Rc::new(RefCell::new(standing(&run, 0.0)));
        let (_app_data, mut harness) = harness_sized(view.clone(), vec2(640.0, 560.0));
        let end = run.last().unwrap().0;
        let mut last = top(&harness, "m1");
        let mut working = Vec::new();
        let mut twice = 0;
        for frame in 0..((end + 1.0) * 120.0) as usize {
            let at = frame as f64 / 120.0;
            *view.borrow_mut() = standing(&run, at);
            let passes = harness.ctx.cumulative_pass_nr();
            harness.step();
            twice += harness.ctx.cumulative_pass_nr() - passes - 1;
            let now = top(&harness, "m1");
            let moved = now - last;
            last = now;
            assert!(moved.abs() <= 6.0, "{moved} points in one frame at {at}");
            if at < end {
                assert!(moved <= 0.0, "{moved} points back at {at}");
            }
            // From when the answer reaches the end of the area.
            if moved != 0.0
                && let Some(line) = harness.query_by_label("Working")
            {
                working.push(line.rect().top());
            }
        }
        assert!(working.len() > 50, "the answer scrolled: {working:?}");
        assert!(
            working.windows(2).all(|pair| pair[0] == pair[1]),
            "{working:?}"
        );
        assert!(twice < 10, "{twice} frames drew twice");
    }

    #[test]
    fn a_new_step_opens_and_one_that_ends_closes() {
        let you = || message("ask", MessageAuthor::You, "When can I plant?");
        let below = || message("below", MessageAuthor::Other, "Soon.");
        let live = || step("live", "Thinking", ActivityState::Running, vec![]);
        let node = |rows: Vec<ViewNode>| {
            let mut node = chat(0);
            node.children.splice(0..0, rows);
            node
        };
        let view = Rc::new(RefCell::new(node(vec![you(), below()])));
        let (_app_data, mut harness) = harness_sized(view.clone(), vec2(640.0, 560.0));
        harness.run();
        let closed = top(&harness, "below");

        let mut play = |rows: Vec<ViewNode>| -> Vec<f32> {
            *view.borrow_mut() = node(rows);
            (0..60)
                .map(|_| {
                    harness.step();
                    top(&harness, "below")
                })
                .collect()
        };
        let opening = play(vec![you(), live(), below()]);
        let open = *opening.last().unwrap();
        assert_eq!(opening[0], closed, "it opens from nothing");
        assert!(open > closed + 30.0);
        assert!(opening.is_sorted(), "{opening:?}");
        let halfway = opening.iter().filter(|at| **at > closed && **at < open);
        assert!(halfway.count() > 10, "{opening:?}");

        let closing = play(vec![you(), below()]);
        assert_eq!(closing[0], open, "it closes from where it was");
        assert_eq!(*closing.last().unwrap(), closed);
        assert!(closing.is_sorted_by(|one, next| one >= next), "{closing:?}");
    }

    /// A chat of your question, a step that opens on its details, and an
    /// answer, with `extra` before the message box.
    fn stepped(extra: Vec<ViewNode>) -> ViewNode {
        let text = "I need the frost dates.\n\nThen the plan.\n\nThen the beds.";
        let inside = vec![leaf("inside", ViewKind::Markdown(text.into()))];
        let mut node = chat(0);
        let mut rows = vec![
            message("ask", MessageAuthor::You, "When can I plant?"),
            step("found", "Thought", ActivityState::Done, inside),
            message("below", MessageAuthor::Other, "Soon."),
        ];
        rows.extend(extra);
        node.children.splice(0..0, rows);
        node
    }

    #[test]
    fn a_step_opened_and_closed_midway_goes_back_smoothly() {
        let view = Rc::new(RefCell::new(stepped(vec![])));
        let (_app_data, mut harness) = harness_sized(view, vec2(640.0, 560.0));
        harness.run();
        let closed = top(&harness, "below");
        let mut seen = vec![closed];
        let mut play = |harness: &mut Harness<'_>, frames: usize| {
            harness
                .get_by_role_and_label(Role::Button, "Thought")
                .click();
            for _ in 0..frames {
                harness.step();
                seen.push(top(harness, "below"));
            }
            *seen.last().unwrap()
        };
        let open = play(&mut harness, 90);
        assert!(open > closed + 60.0);
        assert_eq!(play(&mut harness, 90), closed);
        let midway = play(&mut harness, 10);
        assert!(midway > closed && midway < open);
        assert_eq!(play(&mut harness, 90), closed);
        let most = seen.windows(2).map(|pair| (pair[1] - pair[0]).abs());
        let most = most.fold(0.0, f32::max);
        assert!(most < 10.0, "{most} points in one frame");
        assert!(seen.iter().all(|at| (closed..=open).contains(at)));
    }

    #[test]
    fn a_new_row_leaves_you_where_you_read() {
        let view = Rc::new(RefCell::new(chat(12)));
        let (_app_data, mut harness) = harness(view.clone());
        harness.run();
        harness.hover_at(egui::pos2(450.0, 200.0));
        swipe(&mut harness, 30.0, 10);
        harness.run();
        let before = top(&harness, "m8");
        let working = step("live", "Thinking", ActivityState::Running, vec![]);
        view.borrow_mut().children.insert(12, working);
        for _ in 0..60 {
            harness.step();
            assert_eq!(top(&harness, "m8"), before);
        }
        view.borrow_mut().children.remove(12);
        for _ in 0..60 {
            harness.step();
            assert_eq!(top(&harness, "m8"), before);
        }
    }

    #[test]
    fn turning_motion_off_ends_every_move() {
        let live = || step("live", "Thinking", ActivityState::Running, vec![]);
        for closes in [false, true] {
            let (first, then) = if closes {
                (vec![live()], vec![])
            } else {
                (vec![], vec![live()])
            };
            let view = Rc::new(RefCell::new(stepped(first)));
            let (_app_data, mut harness) = harness_sized(view.clone(), vec2(640.0, 200.0));
            for _ in 0..60 {
                harness.step();
            }
            *view.borrow_mut() = stepped(then);
            for _ in 0..8 {
                harness.step();
            }
            let midway = top(&harness, "below");
            harness
                .ctx
                .all_styles_mut(|style| style.animation_time = 0.0);
            harness.step();
            let rest = top(&harness, "below");
            assert_ne!(rest, midway, "it was moving");
            for _ in 0..30 {
                harness.step();
                assert_eq!(top(&harness, "below"), rest);
            }
        }
    }

    #[test]
    fn an_answer_reads_as_written_once_it_pauses_though_the_run_goes_on() {
        let node = |text: &str| {
            stepped(vec![
                message("answer", MessageAuthor::Other, text),
                step("live", "Working", ActivityState::Running, vec![]),
            ])
        };
        for (text, coming) in [
            ("TODO [optional]", "TODO"),
            ("Use count(*)", "Use"),
            ("See [the guide](https://exa", "See the guide"),
        ] {
            let mut bare = node("");
            bare.children.remove(3);
            let view = Rc::new(RefCell::new(bare));
            let (_app_data, mut harness) = harness_sized(view.clone(), vec2(640.0, 560.0));
            for _ in 0..60 {
                harness.step();
            }
            let first = text.split(' ').next().unwrap();
            for part in [first, text] {
                *view.borrow_mut() = node(part);
                for _ in 0..50 {
                    harness.step();
                }
            }
            assert!(harness.query_by_label(coming).is_some(), "{text} comes");
            for _ in 0..90 {
                harness.step();
            }
            assert!(harness.query_by_label(text).is_some(), "{text} rests");
        }
    }

    #[test]
    fn with_less_motion_a_chat_shows_everything_at_once() {
        let run = run();
        let view = Rc::new(RefCell::new(standing(&run, 0.0)));
        let (_app_data, mut harness) = harness_sized(view.clone(), vec2(640.0, 560.0));
        harness
            .ctx
            .all_styles_mut(|style| style.animation_time = 0.0);
        harness.run();
        for (at, _) in &run {
            *view.borrow_mut() = standing(&run, *at);
            harness.step();
            let last = view.borrow().children.iter().rev().nth(1).unwrap().clone();
            let shown = |harness: &Harness<'_>| match &last.kind {
                ViewKind::Activity { title, .. } => {
                    harness.get_by_label(&title.replace('\u{2002}', " ")).rect()
                }
                _ => harness
                    .get_by_role_and_label(Role::Article, &last.id)
                    .rect(),
            };
            let first = shown(&harness);
            for _ in 0..5 {
                harness.step();
                assert_eq!(shown(&harness), first, "at {at}");
            }
        }
    }

    #[test]
    fn a_footer_shows_while_you_point_and_moves_nothing() {
        let (_app_data, mut harness) = harness(Rc::new(RefCell::new(answered())));
        harness.run();
        let copy = copies(&harness);
        assert_eq!(copy.len(), 2, "one under each answer");
        let places = |harness: &Harness<'_>| {
            let rows = ["you1", "first", "you2", "second"].map(|id| top(harness, id));
            (rows, copies(harness))
        };
        let rest = places(&harness);
        assert_eq!(footer(&harness, copy[0]), (false, false));
        assert_eq!(footer(&harness, copy[1]), (true, false));

        let article = |harness: &Harness<'_>, id: &str| {
            harness.get_by_role_and_label(Role::Article, id).rect()
        };
        let older = article(&harness, "first");
        // Over its text, in the gap above the button, and far beside it.
        for point in [
            older.left_center() + vec2(4.0, 0.0),
            egui::pos2(copy[0].left() + 8.0, copy[0].top() - 4.0),
            egui::pos2(700.0, copy[0].center().y),
        ] {
            harness.hover_at(point);
            harness.step();
            assert_eq!(footer(&harness, copy[0]), (true, true), "at {point}");
            assert_eq!(footer(&harness, copy[1]), (true, false), "at {point}");
            assert_eq!(places(&harness), rest, "at {point}");
        }
        // Over the newest answer's sources.
        let sources = harness.get_by_label_contains("Herbs").rect();
        assert!(copy[1].top() > sources.bottom(), "it's under the sources");
        harness.hover_at(sources.center());
        harness.step();
        assert_eq!(footer(&harness, copy[0]), (false, false));
        assert_eq!(footer(&harness, copy[1]), (true, true));
        assert_eq!(places(&harness), rest);
        // Over your own message.
        let yours = article(&harness, "you2");
        harness.hover_at(yours.center());
        harness.step();
        assert_eq!(footer(&harness, copy[0]), (false, false));
        assert_eq!(footer(&harness, copy[1]), (true, false));
        assert_eq!(places(&harness), rest);
    }

    #[test]
    fn a_footer_shows_for_the_keyboard_and_says_its_details() {
        let (_app_data, mut harness) = harness(Rc::new(RefCell::new(answered())));
        harness.run();
        let copy = copies(&harness);
        let first = |harness: &Harness<'_>| {
            let mut buttons = harness.query_all_by_role_and_label(Role::Button, "Copy");
            buttons.next().unwrap().accesskit_node().description()
        };
        assert_eq!(first(&harness).as_deref(), Some(DETAILS));
        harness
            .query_all_by_role_and_label(Role::Button, "Copy")
            .next()
            .unwrap()
            .focus();
        harness.step();
        harness.step();
        assert_eq!(footer(&harness, copy[0]), (true, true));
        harness.key_down(egui::Key::Enter);
        harness.step();
        assert_eq!(sent(&harness).as_deref(), Some("**Mint** does."));
    }

    #[test]
    fn copy_copies_the_answer_as_written_and_says_so() {
        let (_app_data, mut harness) = harness(Rc::new(RefCell::new(answered())));
        harness.run();
        let button = copies(&harness)[1];
        let press = |harness: &mut Harness<'_>| {
            harness.hover_at(button.center());
            harness.step();
            for pressed in [true, false] {
                harness.event(egui::Event::PointerButton {
                    pos: button.center(),
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
                harness.step();
            }
        };
        let checked = |harness: &Harness<'_>| {
            harness
                .query_by_role_and_label(Role::Button, "Copied")
                .is_some()
        };
        press(&mut harness);
        let text = sent(&harness);
        assert_eq!(text.as_deref(), Some("*Basil* and `thyme`."));
        assert!(checked(&harness));
        for _ in 0..600 {
            harness.step();
        }
        assert!(!checked(&harness));
        assert_eq!(copies(&harness).len(), 2);
        assert_eq!(copies(&harness)[1], button);
    }

    #[test]
    fn copied_stays_a_while_and_starts_over_with_each_press() {
        let (_app_data, mut harness) = harness(Rc::new(RefCell::new(answered())));
        harness.run();
        let button = copies(&harness)[1].center();
        let press = |harness: &mut Harness<'_>| {
            harness.hover_at(button);
            harness.drag_at(button);
            harness.step();
            harness.drop_at(button);
            harness.step();
        };
        let copied = |harness: &Harness<'_>| {
            let label = harness.query_by_role_and_label(Role::Button, "Copied");
            label.is_some()
        };
        let stays = (super::footer::CHECK_STAYS * 120.0) as usize;
        press(&mut harness);
        for _ in 0..stays / 2 {
            harness.step();
        }
        assert!(copied(&harness));
        press(&mut harness);
        for _ in 0..stays - 5 {
            harness.step();
            assert!(copied(&harness), "the second press starts it over");
        }
        for _ in 0..10 {
            harness.step();
        }
        assert!(!copied(&harness));
    }

    /// The answer you copy is often not the newest, and its Copy only shows
    /// while you point at it.
    #[test]
    fn the_check_stays_when_you_point_elsewhere_and_comes_to_rest() {
        let (_app_data, mut harness) = harness(Rc::new(RefCell::new(answered())));
        harness.run();
        let older = copies(&harness)[0];
        assert!(!inked(&harness, older));
        harness.hover_at(older.center());
        harness.drag_at(older.center());
        harness.step();
        harness.drop_at(older.center());
        harness.step();
        harness.hover_at(egui::pos2(1.0, 1.0));
        for _ in 0..60 {
            harness.step();
        }
        assert!(inked(&harness, older), "the check still shows");
        for _ in 0..240 {
            harness.step();
        }
        assert!(!inked(&harness, older));
        harness.run();
    }

    #[test]
    fn a_drag_across_a_footer_copies_only_the_messages() {
        let (_app_data, mut harness) = harness(Rc::new(RefCell::new(answered())));
        harness.run();
        let button = copies(&harness)[0];
        let from = harness.get_by_role_and_label(Role::Label, "Mint").rect();
        let to = harness.get_by_role_and_label(Role::Label, "thyme").rect();
        harness.hover_at(from.left_center());
        harness.step();
        harness.drag_at(from.left_center());
        harness.step();
        harness.hover_at(button.center());
        harness.step();
        harness.hover_at(to.right_center());
        harness.step();
        let copied = copied(&mut harness);
        assert!(copied.starts_with("Mint does."), "{copied}");
        assert!(copied.contains("And in the sun?"), "{copied}");
        assert!(copied.ends_with("Basil and thyme."), "{copied}");
        assert!(
            !copied.contains("Claude") && !copied.contains("Copy"),
            "{copied}"
        );
        assert_eq!(copied.lines().filter(|line| !line.is_empty()).count(), 3);
    }

    /// The footer comes once the answer is written out, over the room the
    /// line under way leaves: what's above moves at most toward it.
    #[test]
    fn a_turn_that_ends_moves_nothing_and_fades_its_footer_in() {
        for (height, sources) in [(900.0, false), (420.0, false), (900.0, true), (420.0, true)] {
            let mut run = run();
            if sources {
                let nodes = &mut run.last_mut().unwrap().1;
                let mut answer = nodes.pop().unwrap();
                answer.children.clear();
                nodes.push(ended(
                    answer,
                    &["Sources\n\n- [Frost](https://example.com)"],
                ));
            }
            let end = run.last().unwrap().0;
            let view = Rc::new(RefCell::new(standing(&run, 0.0)));
            let (_app_data, mut harness) = harness_sized(view.clone(), vec2(640.0, height));
            for frame in 0..(end * 120.0) as usize {
                *view.borrow_mut() = standing(&run, frame as f64 / 120.0);
                harness.step();
                assert!(copies(&harness).is_empty(), "none while the run works");
            }
            let mut last = top(&harness, "answer");
            let (mut moves, mut seen) = (Vec::new(), Vec::new());
            *view.borrow_mut() = standing(&run, end + 1.0);
            for _ in 0..120 {
                harness.step();
                let now = top(&harness, "answer");
                moves.push(now - last);
                last = now;
                let button = copies(&harness)[0];
                seen.push(inked(&harness, button));
            }
            let case = format!("{height} tall, sources {sources}: {moves:?}");
            assert!(moves.iter().all(|moved| moved.abs() <= 6.0), "{case}");
            let up = moves.iter().any(|moved| *moved < 0.0);
            let down = moves.iter().any(|moved| *moved > 0.0);
            assert!(!(up && down), "it goes one way: {case}");
            if height > 800.0 {
                assert!(!up && !down, "nothing scrolls, so nothing moves: {case}");
            }
            let shows = seen.iter().position(|seen| *seen).unwrap();
            // The answer and its sources come first.
            assert!((1..80).contains(&shows), "it shows on frame {shows}");
            assert!(seen[shows..].iter().all(|seen| *seen), "and stays");
        }
    }

    #[test]
    fn a_new_run_keeps_the_copy_of_the_newest_answer() {
        let view = Rc::new(RefCell::new(answered()));
        let (_app_data, mut harness) = harness(view.clone());
        harness.run();
        let mut node = answered();
        let composer = node.children.pop().unwrap();
        node.children
            .push(message("you3", MessageAuthor::You, "And by the pond?"));
        node.children
            .push(step("live", "Thinking", ActivityState::Running, vec![]));
        node.children.push(composer);
        *view.borrow_mut() = node;
        for _ in 0..90 {
            harness.step();
            let copy = copies(&harness);
            assert_eq!(copy.len(), 2);
            assert_eq!(footer(&harness, copy[0]), (false, false));
            assert_eq!(footer(&harness, copy[1]), (true, false));
        }
    }

    /// The text the last frame put on the clipboard.
    fn sent(harness: &Harness<'_>) -> Option<String> {
        let commands = &harness.output().platform_output.commands;
        commands.iter().find_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
    }

    /// Draw a run to one PNG file per frame in the folder `NOURA_FILM`, 60
    /// a second, dark with `NOURA_THEME=dark` and in French with
    /// `NOURA_FILM_LANGUAGE=fr`:
    /// `cargo test -p app-ui --lib film -- --ignored`.
    #[test]
    #[ignore = "draws a run's motion to PNG files, which needs a GPU"]
    fn film() {
        let folder = std::path::PathBuf::from(std::env::var_os("NOURA_FILM").expect("a folder"));
        std::fs::create_dir_all(&folder).unwrap();
        let lang = match std::env::var("NOURA_FILM_LANGUAGE").as_deref() {
            Ok("fr") => Lang::Fr,
            _ => Lang::En,
        };
        let run = run_in(lang);
        let standing = |at: f64| {
            let mut node = standing(&run, at);
            for child in &mut node.children {
                match &mut child.kind {
                    ViewKind::Composer { label, .. } if lang == Lang::Fr => {
                        *label = "Écrire à Noura".into();
                    }
                    ViewKind::Message { text, .. } if lang == Lang::Fr => {
                        *text = text
                            .replace(
                                "stabilizes the never type and the core Allocator trait",
                                "stabilise le type never et le trait Allocator de core",
                            )
                            .replace("Announcing", "Annonce de");
                    }
                    _ => {}
                }
            }
            node
        };
        let view = Rc::new(RefCell::new(standing(0.0)));
        let (_app_data, mut harness) = filmed(view.clone(), vec2(640.0, 560.0));
        let dark = std::env::var("NOURA_THEME").as_deref() == Ok("dark");
        let theme = if dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        harness.ctx.set_theme(theme);
        // You press Copy once the footer shows, then point elsewhere.
        let press = ((run.last().unwrap().0 + 1.0) * 60.0) as usize;
        for frame in 0..press + 150 {
            *view.borrow_mut() = standing(frame as f64 / 60.0);
            if frame + 20 == press {
                let copy = copies(&harness).last().unwrap().center();
                harness.hover_at(copy);
            } else if frame == press || frame == press + 5 {
                let pos = harness.ctx.input(|input| input.pointer.latest_pos());
                harness.event(egui::Event::PointerButton {
                    pos: pos.unwrap(),
                    button: egui::PointerButton::Primary,
                    pressed: frame == press,
                    modifiers: egui::Modifiers::NONE,
                });
            } else if frame == press + 40 {
                harness.hover_at(egui::pos2(600.0, 20.0));
            }
            harness.step();
            let image = harness.render().expect("the window renders");
            image.save(folder.join(format!("{frame:04}.png"))).unwrap();
        }
    }

    /// The messages out of view aren't drawn, and nobody can tell: a page
    /// that has an accessibility tree, which draws them all, looks the same
    /// on every frame.
    #[test]
    fn what_is_out_of_view_is_skipped_and_nothing_shows_it() {
        let long = |streamed: &str, first: &str, runs: bool| {
            let mut node = chat(0);
            let composer = node.children.pop().unwrap();
            for turn in 0..12 {
                let you = format!("you{turn}");
                let question = "What should I plant this spring?";
                node.children
                    .push(message(&you, MessageAuthor::You, question));
                let text = if turn == 0 { first } else { ANSWER };
                let answer = message(&format!("answer{turn}"), MessageAuthor::Other, text);
                node.children.push(ended(answer, &[]));
            }
            if !streamed.is_empty() {
                node.children
                    .push(message("streamed", MessageAuthor::Other, streamed));
            }
            if runs {
                node.children
                    .push(step("live", "Working", ActivityState::Running, vec![]));
                let mut waits = message("waits", MessageAuthor::You, "Only in the shade.");
                if let ViewKind::Message { detail, .. } = &mut waits.kind {
                    *detail = Some("Pending".to_owned());
                }
                node.children.push(waits);
            }
            node.children.push(composer);
            node
        };
        let view = Rc::new(RefCell::new(long("", ANSWER, false)));
        let size = vec2(700.0, 500.0);
        let mut plain = Plain::new(view.clone(), size);
        let mut whole = Plain::new(view.clone(), size);
        whole.ctx.enable_accesskit();
        let mut skipped = false;
        let mut both = |events: Vec<egui::Event>, what: &str| {
            let seen = [&mut plain, &mut whole].map(|page| {
                let output = page.step(events.clone());
                let shapes: Vec<egui::epaint::ClippedShape> = output
                    .shapes
                    .into_iter()
                    .filter(|clipped| {
                        let rect = clipped.shape.visual_bounding_rect();
                        rect.intersect(clipped.clip_rect).is_positive()
                    })
                    .collect();
                let pointer = output.platform_output.cursor_icon;
                let copied = output.platform_output.commands.iter();
                let copied: String = copied
                    .filter_map(|command| match command {
                        egui::OutputCommand::CopyText(text) => Some(text.as_str()),
                        _ => None,
                    })
                    .collect();
                (shapes, pointer, copied)
            });
            assert!(seen[0] == seen[1], "{what} at {}", plain.time);
            let widgets = |page: &Plain| -> usize {
                page.ctx.viewport(|viewport| {
                    let widgets = &viewport.prev_pass.widgets;
                    let layers = widgets.layer_ids();
                    layers.map(|layer| widgets.get_layer(layer).count()).sum()
                })
            };
            skipped |= widgets(&plain) < widgets(&whole);
            let [(shapes, _, copied), _] = seen;
            let text = shapes.iter().rev().find_map(|clipped| {
                let egui::Shape::Text(text) = &clipped.shape else {
                    return None;
                };
                let found = text.galley.text().starts_with("Check the soil");
                found.then(|| text.visual_bounding_rect().right_center())
            });
            (copied, text)
        };
        let point = |x: f32, y: f32| egui::Event::PointerMoved(egui::pos2(x, y));
        let button = |x: f32, y: f32, pressed: bool| egui::Event::PointerButton {
            pos: egui::pos2(x, y),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let key = |key: egui::Key, modifiers: egui::Modifiers| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        for _ in 0..30 {
            both(vec![], "at rest");
        }
        both(vec![point(350.0, 200.0)], "pointing");
        for delta in [40.0, -25.0, 90.0, 400.0, -130.0] {
            for _ in 0..25 {
                both(vec![wheel(delta)], "scrolling");
            }
        }
        // An answer comes in at the end, seen from the middle and the end.
        for wheels in [0.0, -900.0] {
            for end in (0..ANSWER.len()).step_by(9) {
                let text = ANSWER.get(..end).unwrap_or(ANSWER);
                *view.borrow_mut() = long(text, ANSWER, true);
                both(vec![wheel(wheels)], "streaming");
            }
        }
        *view.borrow_mut() = long(ANSWER, ANSWER, false);
        for _ in 0..90 {
            both(vec![], "a run that ends");
        }
        // A message out of view changes, which moves the others.
        *view.borrow_mut() = long(ANSWER, "Short now.", false);
        for frame in 0..160 {
            both(vec![wheel(if frame < 80 { 0.0 } else { 90.0 })], "a change");
        }
        // The keyboard goes from link to link and button to button.
        for frame in 0..60 {
            let modifiers = if frame % 20 < 10 {
                egui::Modifiers::NONE
            } else {
                egui::Modifiers::SHIFT
            };
            both(vec![key(egui::Key::Tab, modifiers)], "Tab");
            both(vec![], "Tab");
        }
        // Text gets selected past what shows, and stays selected.
        for _ in 0..60 {
            both(vec![wheel(-900.0)], "back to the end");
        }
        let (_, last) = both(vec![], "back to the end");
        let start = last.expect("the end of an answer shows") - vec2(4.0, 0.0);
        both(vec![point(start.x, start.y)], "selecting");
        both(vec![button(start.x, start.y, true)], "selecting");
        for _ in 0..80 {
            both(vec![point(180.0, 2.0)], "selecting");
        }
        both(vec![button(180.0, 2.0, false)], "selected");
        for delta in [300.0, -300.0] {
            for _ in 0..20 {
                both(vec![wheel(delta)], "selected");
            }
        }
        let (copied, _) = both(vec![egui::Event::Copy], "copying");
        assert!(copied.contains("Water in the morning."), "{copied:?}");
        both(vec![button(690.0, 200.0, true)], "deselected");
        both(vec![button(690.0, 200.0, false)], "deselected");
        for _ in 0..20 {
            both(vec![wheel(200.0)], "scrolling after");
        }
        assert!(skipped, "it draws them all");
    }

    /// The picture in a message out of view goes, which makes the message
    /// shorter though its text stays: the page still looks as one that
    /// draws every message, at the end and all the way up.
    #[test]
    fn a_message_out_of_view_whose_files_change_moves_nothing_later() {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("Garden");
        std::fs::create_dir_all(&root).unwrap();
        app_core::WorkspaceService::new(app_data.path())
            .create(&root)
            .unwrap();
        let photo = root.join("photo.png");
        image::RgbImage::new(40, 20).save(&photo).unwrap();
        let app = Rc::new(RefCell::new(App::launch(app_data.path())));
        let said = "Which bed is it?\n\n![[photo.png]]";
        let wait_for = |there: bool| {
            let from = std::time::Instant::now();
            loop {
                app.borrow_mut().poll();
                let files = app.borrow().message_files(said);
                if files.len() == 1 && files[0].path.is_some() == there {
                    return;
                }
                assert!(from.elapsed().as_secs() < 60, "the files are never listed");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        wait_for(true);

        let mut node = chat(0);
        let composer = node.children.pop().unwrap();
        for turn in 0..12 {
            let text = if turn == 0 { said } else { "And now?" };
            let id = format!("you{turn}");
            node.children.push(message(&id, MessageAuthor::You, text));
            let answer = message(&format!("answer{turn}"), MessageAuthor::Other, ANSWER);
            node.children.push(ended(answer, &[]));
        }
        node.children.push(composer);
        let view = Rc::new(RefCell::new(node));
        let mut pages = [false, true].map(|whole| {
            let ctx = egui::Context::default();
            if whole {
                ctx.enable_accesskit();
            }
            Plain {
                ctx,
                draw: Box::new(page_of(app.clone(), view.clone())),
                time: 0.0,
                size: vec2(700.0, 500.0),
                _app_data: tempfile::tempdir().unwrap(),
            }
        });
        let mut both = |delta: f32, what: &str| {
            let seen = pages.each_mut().map(|page| {
                let output = page.step(vec![
                    egui::Event::PointerMoved(egui::pos2(350.0, 200.0)),
                    wheel(delta),
                ]);
                let texts: Vec<(String, egui::Rect)> = output
                    .shapes
                    .iter()
                    .filter_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) => {
                            let rect = text.visual_bounding_rect();
                            let shows =
                                rect.is_finite() && rect.intersect(clipped.clip_rect).is_positive();
                            shows.then(|| (text.galley.text().to_owned(), rect))
                        }
                        _ => None,
                    })
                    .collect();
                texts
            });
            assert_eq!(seen[0], seen[1], "{what}");
            seen[0].iter().any(|(text, _)| text == "Which bed is it?")
        };
        both(0.0, "pointing");
        for _ in 0..30 {
            assert!(!both(0.0, "at rest"));
        }
        std::fs::remove_file(&photo).unwrap();
        wait_for(false);
        for _ in 0..30 {
            both(0.0, "the picture is gone");
        }
        let mut seen = false;
        for _ in 0..200 {
            seen |= both(60.0, "scrolling up");
        }
        assert!(seen, "it scrolls to the message");
    }

    /// Report the time each frame takes while chats of several lengths
    /// scroll and while an answer streams in at their end. It measures
    /// egui's layout on the CPU, not the GPU:
    /// `cargo test -p app-ui --release --lib chat_frame_times -- --ignored --nocapture`.
    #[test]
    #[ignore = "a timing report"]
    fn chat_frame_times() {
        let report = |name: &str, mut frames: Vec<std::time::Duration>| {
            frames.sort();
            let at = |fraction: f64| {
                frames[((frames.len() - 1) as f64 * fraction) as usize].as_secs_f64() * 1000.0
            };
            println!(
                "{name}: p50 {:.2} ms, p95 {:.2} ms, max {:.2} ms",
                at(0.5),
                at(0.95),
                at(1.0)
            );
        };
        for turns in [5, 25, 100] {
            let long = |streamed: &str| {
                let mut node = chat(0);
                let composer = node.children.pop().unwrap();
                for turn in 0..turns {
                    node.children.push(message(
                        &format!("you{turn}"),
                        MessageAuthor::You,
                        "What should I plant this spring?",
                    ));
                    node.children.push(message(
                        &format!("answer{turn}"),
                        MessageAuthor::Other,
                        &format!("{ANSWER}\n\n{ANSWER}"),
                    ));
                }
                node.children
                    .push(message("streamed", MessageAuthor::Other, streamed));
                node.children.push(composer);
                node
            };
            let whole = format!("{ANSWER}\n\n{ANSWER}\n\n{ANSWER}");
            let view = Rc::new(RefCell::new(long("Done.")));
            let mut plain = Plain::new(view.clone(), vec2(900.0, 700.0));
            for _ in 0..60 {
                plain.step(vec![]);
            }
            let mut frames = Vec::new();
            for end in (0..whole.len()).step_by(4) {
                *view.borrow_mut() = long(&whole[..end]);
                let start = std::time::Instant::now();
                plain.step(vec![]);
                frames.push(start.elapsed());
            }
            report(&format!("{turns} turns, streaming, as the app"), frames);
            plain.step(vec![egui::Event::PointerMoved(egui::pos2(450.0, 200.0))]);
            let mut frames = Vec::new();
            for _ in 0..200 {
                let start = std::time::Instant::now();
                plain.step(vec![wheel(12.0)]);
                frames.push(start.elapsed());
            }
            report(&format!("{turns} turns, scrolling, as the app"), frames);

            let view = Rc::new(RefCell::new(long("Done.")));
            let (_app_data, mut harness) = harness_sized(view.clone(), vec2(900.0, 700.0));
            harness.run();
            harness.hover_at(egui::pos2(450.0, 200.0));
            let mut frames = Vec::new();
            for _ in 0..200 {
                harness.event(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0.0, 12.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Trackpad,
                    modifiers: egui::Modifiers::NONE,
                });
                let start = std::time::Instant::now();
                harness.step();
                frames.push(start.elapsed());
            }
            report(&format!("{turns} turns, scrolling"), frames);
            // egui smooths the last of the scrolling out first.
            for _ in 0..60 {
                harness.step();
            }

            harness
                .get_by_role_and_label(Role::Button, "Scroll to end")
                .click();
            harness.run();
            let mut frames = Vec::new();
            for end in (0..whole.len()).step_by(4) {
                *view.borrow_mut() = long(&whole[..end]);
                let start = std::time::Instant::now();
                harness.step();
                frames.push(start.elapsed());
            }
            report(&format!("{turns} turns, streaming"), frames);

            // Everything selected, most of it out of view.
            *view.borrow_mut() = long(&whole);
            harness.run();
            let above = egui::pos2(200.0, -10.0);
            let last = "Check the soil, then plant after the last frost.";
            let label = harness
                .query_all_by_role_and_label(Role::Label, last)
                .last()
                .unwrap()
                .rect();
            harness.hover_at(label.right_center() - vec2(1.0, 0.0));
            harness.step();
            harness.drag_at(label.right_center() - vec2(1.0, 0.0));
            harness.step();
            harness.hover_at(label.center());
            harness.step();
            harness.hover_at(above);
            for _ in 0..turns * 100 {
                harness.step();
                if top(&harness, "you0") > 0.0 {
                    break;
                }
            }
            assert!(top(&harness, "you0") > 0.0, "all of it is selected");
            let mut frames = Vec::new();
            for _ in 0..100 {
                let start = std::time::Instant::now();
                harness.step();
                frames.push(start.elapsed());
            }
            harness.drop_at(above);
            report(&format!("{turns} turns, all selected"), frames);
        }
    }
}

//! Conversations: a column of messages in the middle of the page that
//! scrolls on its own and keeps to its end, your messages in a bubble at
//! the end of the line and the others as Markdown at the start, quiet
//! rows for the steps taken along the way that open to show what they
//! did, and a box to write the next message in, pinned under the column.
//!
//! The composer's text stays until the plugin draws the box with another
//! value or you send it, as a form's input does. Enter sends and
//! Shift-Enter starts a new line.

use app_core::{
    ActivityState, Field, InputValue, MessageAuthor, PluginEvent, Submission, ViewKind, ViewNode,
};
use egui::{
    Align, Color32, Frame, Key, KeyboardShortcut, Label, Layout, Modifiers, Rect, RichText,
    ScrollArea, Sense, Stroke, TextEdit, Ui, UiBuilder, WidgetInfo, accesskit::Role, pos2,
    scroll_area, vec2,
};

use super::{Kit, form};
use crate::theme::{
    HAIRLINE, SPACE_4, SPACE_8, SPACE_12, SPACE_16, SPACE_24, SPACE_32, TITLE_SIZE, card_radius,
    control_sm_radius, margin, margin_xy, modal_radius, popover_frame, surface_shadow,
};
use crate::{
    common::{Btn, NodeBounds, Size, Variant, mix},
    icons, markdown,
    theme::{BODY_SIZE, ICON_SMALL, ICON_XS, Palette, SUPPORTING_SIZE, Weight, font, pill},
};

/// The widest a conversation's column runs, as in the chat apps it
/// follows.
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
    /// The first node it showed, which changes when another conversation
    /// takes its place, such as another chat.
    first: Option<String>,
    /// Scroll to the end next frame, as after a press of the button that
    /// goes back down.
    to_end: bool,
    /// How tall its composer drew last frame.
    composer: f32,
    /// The scroll offset of its end last frame.
    end: f32,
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
    let column = (rect.width() - 2.0 * GUTTER).clamp(0.0, COLUMN_WIDTH);
    let left = rect.center().x - column / 2.0;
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
    let empty = body
        .iter()
        .all(|child| matches!(child.kind, ViewKind::Empty { .. }));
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
                (messages, left, column),
                &mut held,
                kit,
            );
        }
    }
    kit.quiet = quiet;
    held.first = body.first().map(|child| child.id.clone());
    ui.data_mut(|data| data.insert_temp(held_id, held));
}

/// The conversation's messages in `area`, in the column at `left`
/// `column` points wide, scrolling on their own and keeping to the end,
/// with a button back to the end while you're scrolled up.
fn messages_area(
    ui: &mut Ui,
    node: &ViewNode,
    body: &[ViewNode],
    (area, left, column): (Rect, f32, f32),
    held: &mut Held,
    kit: &mut Kit,
) {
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
    let first = body.first().map(|child| child.id.clone());
    if held.to_end || held.first != first {
        // A new scroll state keeps to the end and has no speed left from
        // the old one. An offset past the end would spring back instead.
        scroll_area::State::default().store(ui.ctx(), id);
        drawn = held.end.max(0.0);
        scroll = scroll.vertical_scroll_offset(drawn);
        held.to_end = false;
    }
    let output = scroll.show(&mut area_ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add_space(SPACE_24);
        let top = ui.cursor().top();
        // The column has no end of its own: it grows with what it holds.
        let rect = Rect::from_min_size(pos2(left, top), vec2(column, COLUMN_ROOM));
        ui.bounded_scope(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.set_width(column);
                ui.spacing_mut().item_spacing.y = SPACE_12;
                blocks(ui, body, kit);
            },
        );
        ui.add_space(SPACE_24);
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
    let end = output.content_size.y - output.inner_rect.height();
    // egui draws the messages at the offset the last frame left, then moves
    // a column kept to its end to the new end for the next frame and asks
    // for none. When the end moved, this frame drew the messages at the old
    // one, and they would jump to the new one only when something next
    // asked for a frame, such as the caret blinking. The frame starts over
    // instead, at the new end.
    let kept_to_end = output.state.unclamped_offset().y == end;
    if kept_to_end && (drawn - end).abs() > 0.1 {
        ui.ctx()
            .request_discard("the end of the conversation moved");
    }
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
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Scroll to end"));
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

/// The nodes of a conversation or an open activity, top to bottom, with
/// more room before a message and each run of buttons on one row.
fn blocks(ui: &mut Ui, nodes: &[ViewNode], kit: &mut Kit) {
    let mut index = 0;
    while index < nodes.len() {
        let node = &nodes[index];
        if index > 0 && matches!(node.kind, ViewKind::Message { .. }) {
            ui.add_space(SPACE_12);
        }
        let run = nodes[index..]
            .iter()
            .take_while(|node| matches!(node.kind, ViewKind::Button { .. }))
            .count();
        if run > 1 {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = crate::theme::spacing(ui.ctx()).gap_inline;
                for button in &nodes[index..index + run] {
                    super::node(ui, button, kit);
                }
            });
            index += run;
        } else {
            super::node(ui, node, kit);
            index += 1;
        }
    }
}

/// A quiet line of text, as a conversation shows its text.
pub(super) fn quiet_line(ui: &mut Ui, text: &str) {
    let palette = Palette::of(ui.ctx());
    ui.add(
        Label::new(
            RichText::new(text)
                .size(SUPPORTING_SIZE)
                .color(palette.muted_foreground),
        )
        .wrap(),
    );
}

/// A message: yours in a bubble at the end of the line, as you wrote it;
/// another's as Markdown at the start, with no bubble. A quiet line and a
/// warning go under it.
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
                MessageAuthor::You => bubble(ui, text, &palette),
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
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        if let Some(url) = markdown::show(ui, text) {
                            kit.link = Some(url);
                        }
                    });
                }
            }
            if let Some(detail) = detail {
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
                    ui.add(
                        Label::new(
                            RichText::new(warning)
                                .size(SUPPORTING_SIZE)
                                .color(palette.destructive),
                        )
                        .wrap(),
                    );
                });
            }
        });
    });
}

/// Your message in its bubble: a rounded message card as wide as its
/// text up to most of the column.
fn bubble(ui: &mut Ui, text: &str, palette: &Palette) {
    let room = (ui.available_width() * BUBBLE_SHARE - 32.0).max(48.0);
    let body = font(ui.ctx(), BODY_SIZE, Weight::Regular);
    let wrapped = ui
        .painter()
        .layout(text.to_owned(), body.clone(), palette.foreground, room);
    let text_size = vec2(wrapped.size().x.ceil().min(room), wrapped.size().y.ceil());
    let padding = vec2(16.0, 10.0);
    let (rect, _) = ui.allocate_exact_size(text_size + padding * 2.0, Sense::hover());
    ui.painter().rect(
        rect,
        card_radius(),
        palette.muted,
        Stroke::new(HAIRLINE, palette.border),
        egui::StrokeKind::Inside,
    );
    let inner = Rect::from_min_size(rect.min + padding, text_size);
    ui.bounded_scope(
        UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.add(Label::new(RichText::new(text).font(body).color(palette.foreground)).wrap());
        },
    );
}

/// Three dots that say an answer has started and more is coming, animated
/// in a wave unless reduced motion is enabled.
fn coming(ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(32.0, 20.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Status, true, "Thinking"));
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

/// What a step's state reads as, and the icon and color it shows in.
fn state_look(
    state: ActivityState,
    palette: &Palette,
    lang: app_core::i18n::Lang,
) -> (&'static str, icons::Icon, Color32) {
    match state {
        ActivityState::Waiting => (
            lang.pick("Waiting", "En attente", "Esperando"),
            icons::CIRCLE,
            palette.muted_foreground,
        ),
        ActivityState::Running => (
            lang.pick("Running", "En cours", "En ejecución"),
            icons::SPINNER,
            palette.muted_foreground,
        ),
        ActivityState::Done => (
            lang.pick("Done", "Terminé", "Listo"),
            icons::DONE,
            palette.muted_foreground,
        ),
        ActivityState::Failed => (
            lang.pick("Failed", "Échec", "Error"),
            icons::FAILED,
            palette.destructive,
        ),
        ActivityState::Denied => (
            lang.pick("Denied", "Refusé", "Denegado"),
            icons::CLOSE,
            palette.muted_foreground,
        ),
        ActivityState::Stopped => (
            lang.pick("Stopped", "Arrêté", "Detenido"),
            icons::STOP,
            palette.muted_foreground,
        ),
    }
}

/// A step taken along the way: a quiet row with its state's icon, its
/// title and, unless it's done, its state. One with children opens on a
/// click and shows them in a box under the row.
pub(super) fn activity(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    let ViewKind::Activity { title, state } = &node.kind else {
        return;
    };
    let palette = Palette::of(ui.ctx());
    let id = kit.id(&node.id);
    let opens = !node.children.is_empty();
    let mut open: bool = opens && ui.data(|data| data.get_temp(id)).unwrap_or(false);
    let (said, icon, color) = state_look(*state, &palette, kit.app.lang());
    let height = 28.0;
    let width = ui.available_width();
    let text_font = font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular);
    let badge_font = font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium);
    let badge = (*state != ActivityState::Done).then(|| {
        ui.painter()
            .layout_no_wrap(said.to_owned(), badge_font, color)
    });
    let badge_width = badge
        .as_ref()
        .map_or(0.0, |galley| galley.size().x + 16.0 + 8.0);
    let caret_width = if opens { 24.0 } else { 0.0 };
    let title_room = (width - 8.0 - 22.0 - badge_width - caret_width - 8.0).max(24.0);
    let title_galley = egui::WidgetText::from(RichText::new(title).font(text_font)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        title_room,
        egui::TextStyle::Small,
    );
    let row_width =
        (8.0 + 22.0 + title_galley.size().x + badge_width + caret_width + 8.0).min(width);
    let sense = if opens {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(row_width, height), sense);
    let role = if opens { Role::Button } else { Role::Label };
    response.widget_info(|| WidgetInfo::labeled(role, true, title.as_str()));
    let spoken = said.to_owned();
    ui.ctx().accesskit_node_builder(response.id, |builder| {
        builder.set_description(spoken);
        if opens {
            builder.set_expanded(open);
        }
    });
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if opens {
            if response.is_pointer_button_down_on() {
                painter.rect_filled(
                    rect,
                    control_sm_radius(),
                    mix(palette.accent, palette.foreground, 0.04),
                );
            } else if response.hovered() {
                painter.rect_filled(rect, control_sm_radius(), palette.accent);
            }
        }
        if response.has_focus() {
            crate::common::focus_ring(painter, rect, control_sm_radius(), &palette);
        }
        let mut x = rect.left() + 8.0;
        let square = Rect::from_center_size(
            pos2(x + ICON_SMALL / 2.0, rect.center().y),
            vec2(ICON_SMALL, ICON_SMALL),
        );
        if *state == ActivityState::Running {
            crate::common::paint_spinner(ui, square, color);
        } else {
            icons::paint(ui.painter(), icon, square, color, false);
        }
        let painter = ui.painter();
        x += 22.0;
        let text_color = if *state == ActivityState::Failed {
            palette.destructive
        } else {
            palette.muted_foreground
        };
        let y = rect.center().y - title_galley.size().y / 2.0;
        let title_width = title_galley.size().x;
        painter.galley(pos2(x, y), title_galley, text_color);
        x += title_width + 8.0;
        if let Some(badge) = badge {
            let pill_rect = Rect::from_min_size(
                pos2(x, rect.center().y - 10.0),
                vec2(badge.size().x + 16.0, 20.0),
            );
            painter.rect(
                pill_rect,
                pill(),
                palette.muted,
                Stroke::new(HAIRLINE, palette.border),
                egui::StrokeKind::Inside,
            );
            painter.galley(pill_rect.center() - badge.size() / 2.0, badge, color);
            x = pill_rect.right() + 8.0;
        }
        if opens {
            let caret = if open {
                icons::CARET_DOWN
            } else {
                icons::CARET_RIGHT
            };
            let square =
                Rect::from_center_size(pos2(x + 6.0, rect.center().y), vec2(ICON_XS, ICON_XS));
            icons::paint(painter, caret, square, palette.muted_foreground, false);
        }
    }
    if response.clicked() {
        open = !open;
    }
    if opens {
        ui.data_mut(|data| data.insert_temp(id, open));
    }
    if open {
        let dark = ui.visuals().dark_mode;
        Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(HAIRLINE, palette.border))
            .corner_radius(card_radius())
            .inner_margin(margin(SPACE_12))
            .shadow(surface_shadow(dark))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = crate::theme::spacing(ui.ctx()).gap_stack;
                blocks(ui, &node.children, kit);
            });
    }
}

/// What a composer remembers between frames, in egui's memory under its
/// ID.
#[derive(Clone)]
struct Draft {
    /// The value the plugin drew last.
    drawn: String,
    text: String,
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
    let id = kit.id(&node.id);
    let text_id = id.with("text");
    let mut draft = ui
        .data(|data| data.get_temp::<Draft>(id))
        .filter(|draft| draft.drawn == parts.value)
        .unwrap_or_else(|| Draft {
            drawn: parts.value.to_owned(),
            text: parts.value.to_owned(),
        });
    let focused = ui.memory(|memory| memory.has_focus(text_id));
    let entered =
        focused && ui.input(|input| input.key_pressed(Key::Enter) && input.modifiers.is_none());
    let dark = ui.visuals().dark_mode;
    let stroke = if focused {
        palette.brand
    } else {
        palette.border
    };
    let mut send = false;
    let mut stop = false;
    let builder = UiBuilder::new()
        .accessibility_role(Role::Form)
        .accessibility_label(parts.label);
    ui.bounded_scope(builder, |ui| {
        let frame = Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(HAIRLINE, stroke))
            .corner_radius(modal_radius())
            .inner_margin(margin(SPACE_8))
            .shadow(surface_shadow(dark))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ScrollArea::vertical()
                    .id_salt((&node.id, "text"))
                    .max_height(COMPOSER_TEXT_HEIGHT)
                    .show(ui, |ui| {
                        let response = ui
                            .add(
                                TextEdit::multiline(&mut draft.text)
                                    .id(text_id)
                                    .hint_text(parts.label)
                                    .frame(Frame::NONE.inner_margin(margin_xy(SPACE_12, SPACE_8)))
                                    .desired_rows(1)
                                    .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
                                    .desired_width(f32::INFINITY),
                            )
                            .accessible_name(parts.label);
                        // Clicking the card's empty room writes in the box,
                        // and Reply in Waiting for you hands it the keyboard.
                        let replying = match kit.place {
                            super::Place::Page(page) => kit.app.take_composer_focus(page),
                            _ => false,
                        };
                        if response.clicked() || replying {
                            response.request_focus();
                        }
                    });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_4;
                    if ui.available_width() < FOLD_ROOM && !node.children.is_empty() {
                        folded(ui, node, kit);
                    } else {
                        for child in &node.children {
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
                            Some(label) => {
                                stop = Btn::icon_only(icons::STOP, label)
                                    .variant(Variant::Default)
                                    .show(ui)
                                    .clicked();
                            }
                            None => {
                                let ready = !draft.text.trim().is_empty();
                                let pressed = Btn::icon_only(icons::SEND, parts.send)
                                    .variant(Variant::Default)
                                    .enabled(ready)
                                    .show(ui)
                                    .clicked();
                                send = ready && (pressed || entered);
                            }
                        }
                    });
                });
            });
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
            value: InputValue::Multiline(draft.text.clone()),
        }];
        let mut whole = true;
        form::inputs(ui, node, kit, &mut fields, &mut whole);
        kit.events.push(PluginEvent::Submitted(Submission {
            node: node.id.clone(),
            fields,
        }));
        draft.text.clear();
        ui.memory_mut(|memory| memory.request_focus(text_id));
    }
    ui.data_mut(|data| data.insert_temp(id, draft));
}

/// A composer narrower than this folds its choices and buttons into one
/// menu, as in a side panel.
const FOLD_ROOM: f32 = 400.0;

/// A composer's choices and buttons folded into one menu, named More:
/// each choice's options under its name, with a check on the chosen one,
/// each button's menu under its name, and each other button as an item.
fn folded(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    let trigger = Btn::icon_only(icons::MORE, "More")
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
            for (index, child) in node.children.iter().enumerate() {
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
                        crate::common::menu_label(ui, "Run on");
                        for place in &menu.places {
                            let checked = place.current;
                            let enabled = match place.unavailable {
                                Some(app_core::PlaceUnavailable::NeedsPlan) => true,
                                Some(_) => false,
                                None => !place.current,
                            };
                            let detail = place.unavailable.map(|reason| reason.label());
                            let label = place.location.name(platform);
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

    use app_core::{App, MessageAuthor, ViewKind, ViewNode};
    use egui::{Id, Vec2, accesskit::Role, vec2};
    use egui_kittest::{Harness, kittest::Queryable};

    use super::super::{Kit, Place};

    fn leaf(id: &str, kind: ViewKind) -> ViewNode {
        ViewNode {
            id: id.to_owned(),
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
        let app_data = tempfile::tempdir().unwrap();
        let mut app = App::launch(app_data.path());
        let mut themed = false;
        let harness = Harness::builder()
            .with_size(size)
            .with_pixels_per_point(2.0)
            .with_step_dt(1.0 / 120.0)
            .with_max_steps(240)
            .build_ui(move |ui| {
                if !themed {
                    crate::theme::install(ui.ctx());
                    themed = true;
                }
                let mut kit = Kit {
                    window: Id::unique("window"),
                    place: Place::Page("chat"),
                    app: &mut app,
                    events: Vec::new(),
                    link: None,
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
                };
                let node = view.borrow().clone();
                super::conversation(ui, &node, "Chat", &mut kit);
            });
        (app_data, harness)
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
    fn a_chat_kept_to_its_end_lands_there_in_the_frame_that_grew_it() {
        let view = Rc::new(RefCell::new(chat(12)));
        let (_app_data, mut harness) = harness(view.clone());
        let before = settled(&mut harness, "m11");
        assert!(
            before.windows(2).all(|pair| pair[0] == pair[1]),
            "{before:?}"
        );

        // A new message: the earlier ones move up once, in the frame that
        // drew it, and stay.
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

            harness
                .get_by_role_and_label(Role::Button, "Scroll to end")
                .click();
            harness.run();
            let whole = format!("{ANSWER}\n\n{ANSWER}\n\n{ANSWER}");
            let mut frames = Vec::new();
            for end in (0..whole.len()).step_by(4) {
                *view.borrow_mut() = long(&whole[..end]);
                let start = std::time::Instant::now();
                harness.step();
                frames.push(start.elapsed());
            }
            report(&format!("{turns} turns, streaming"), frames);
        }
    }
}

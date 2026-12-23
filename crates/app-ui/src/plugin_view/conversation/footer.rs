//! The footer under a finished answer: Copy, and the answer's details
//! beside it while you point at the answer. Everything in it is painted,
//! so a selection dragged across it takes none of it.
//!
//! An answer is for reading, so its footer stays quiet: the newest one
//! shows Copy, which you most likely want, and the rest waits until you
//! point. Its room is always kept and Copy never moves, so pointing around
//! a chat shifts nothing.

use app_core::{ViewKind, ViewNode};
use egui::{Popup, PopupKind, Rect, Sense, Ui, WidgetInfo, accesskit::Role, pos2, vec2};

use super::{
    motion::{Footing, now, smooth},
    stream::Stream,
    words::{self, CHANGE, GOES, RISES},
};
use crate::{
    common::{focus_ring, mix},
    icons,
    plugin_view::Kit,
    theme::{
        Palette, SPACE_4, SPACE_8, SUPPORTING_SIZE, Weight, font, prefers_reduced_motion, radius,
    },
};

/// The side of the Copy button, and of its glyph.
const BUTTON: f32 = 20.0;
const GLYPH: f32 = 14.0;

/// The room a footer takes under its answer, with the gap above it.
pub(super) const ROOM: f32 = SPACE_8 + BUTTON;

/// How long a new footer waits, in seconds, and how long it then takes to
/// show. The words of the run's last line are gone after the wait.
const WAIT: f64 = 0.1;
const APPEARS: f64 = 0.18;

/// How long the check takes to come after a press, in seconds. It's about
/// as quick as a change can be and still be seen, since it answers a press.
const CHECK_COMES: f64 = 0.12;

/// How long the check and `Copied` stay after a press, in seconds: one look
/// and one spoken word, and it's Copy again when you come back for more.
pub(super) const CHECK_STAYS: f64 = 1.5;

/// How strong the details show beside the answer's quiet lines.
const FAINT: f32 = 0.78;

/// What a footer remembers between frames.
#[derive(Clone, Copy, Default)]
struct Held {
    /// When it starts to fade in, once its answer is written out.
    starts: Option<f64>,
    /// When you last pressed Copy.
    copied: Option<f64>,
}

/// The details of the answer `node`, which has a footer, or none for any
/// other node.
pub(super) fn details(node: &ViewNode) -> Option<&str> {
    match (&node.kind, &node.children.last()?.kind) {
        (ViewKind::Message { .. }, ViewKind::Text(details)) => Some(details),
        _ => None,
    }
}

/// How far a change that is `from` of the way in time shows, from 0 to 1.
fn eased(from: f64) -> f32 {
    smooth(from as f32)
}

/// How the button's glyph draws.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Face {
    check: bool,
    /// How strong it shows, from 0 to 1.
    strength: f32,
    /// How far below its place it is, in points.
    below: f32,
}

/// The button's glyph `since` seconds after a press, or without one. It
/// changes as the words of a step's line do, so the chat has one way to
/// change in place: the old one rises and fades, then the new one rises in.
/// A press skips the first half of that, because you wait for its answer.
/// Going back to Copy takes all of it, so it draws no second look.
fn face(since: Option<f64>, still: bool) -> Face {
    let comes = |check: bool, come: f32| Face {
        check,
        strength: come,
        below: RISES * (1.0 - come),
    };
    let Some(since) = since else {
        return comes(false, 1.0);
    };
    if still {
        return comes(since < CHECK_STAYS, 1.0);
    }
    if since < CHECK_STAYS {
        // Fast at first, so the button never looks empty.
        let left = (1.0 - since / CHECK_COMES).clamp(0.0, 1.0) as f32;
        return comes(true, 1.0 - left * left);
    }
    let share = ((since - CHECK_STAYS) / CHANGE) as f32;
    if share < GOES {
        let gone = smooth(share / GOES);
        Face {
            check: true,
            strength: 1.0 - gone,
            below: -RISES * gone,
        }
    } else {
        comes(false, smooth((share - GOES) / (1.0 - GOES)))
    }
}

/// Draw the footer of the answer `node` in its `footing`. The newest one
/// always shows Copy.
pub(super) fn show(
    ui: &mut Ui,
    node: &ViewNode,
    details: &str,
    footing: &Footing,
    newest: bool,
    kit: &mut Kit,
) {
    let ViewKind::Message { text, .. } = &node.kind else {
        return;
    };
    let id = kit.id(&node.id).with("footer");
    let room = footing.room;
    // The glyph has some room of its own, so the button starts a little
    // before the text for the two to line up.
    let button = Rect::from_min_size(
        pos2(room.left() - SPACE_4, room.bottom() - BUTTON),
        vec2(BUTTON, BUTTON),
    );
    // Out of view, it still takes the keyboard.
    let response = ui.interact(button, id, Sense::click());
    let visible = ui.is_rect_visible(footing.answer.union(room));
    let focused = response.has_focus();
    if response.gained_focus() && !ui.clip_rect().contains_rect(button) {
        ui.scroll_to_rect(button.expand(SPACE_8), None);
    }

    let time = now(ui);
    let still = prefers_reduced_motion(ui.ctx());
    let mut held: Held = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    let before = (held.starts, held.copied);
    let strength = match footing.came {
        Some(came) if !still => {
            let stream = kit.id(&node.id).with("stream");
            let written = !ui
                .data(|data| data.get_temp::<Stream>(stream))
                .is_some_and(|stream| stream.behind());
            if held.starts.is_none() && written && footing.rests {
                held.starts = Some(time.max(came + WAIT));
            }
            let strength = held
                .starts
                .map_or(0.0, |starts| eased((time - starts) / APPEARS));
            if strength < 1.0 {
                ui.ctx().request_repaint();
            }
            strength
        }
        _ => 1.0,
    };

    if response.clicked() && strength > 0.0 {
        ui.ctx().copy_text(text.clone());
        held.copied = Some(time);
    }
    let since = held
        .copied
        .map(|copied| time - copied)
        .filter(|since| *since < CHECK_STAYS + if still { 0.0 } else { CHANGE });
    if since.is_none() {
        held.copied = None;
    }
    let copied = since.is_some_and(|since| since < CHECK_STAYS);
    if (held.starts, held.copied) != before {
        ui.data_mut(|data| data.insert_temp(id, held));
    }
    let lang = kit.app.lang();
    let label = if copied {
        lang.pick("Copied", "Copié", "Copiado")
    } else {
        lang.pick("Copy", "Copier", "Copiar")
    };
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    ui.ctx().accesskit_node_builder(response.id, |builder| {
        if !details.is_empty() {
            builder.set_description(details);
        }
    });
    if let Some(since) = since {
        let moves = !still && !(CHECK_COMES..CHECK_STAYS).contains(&since);
        let left = if moves { 0.0 } else { CHECK_STAYS - since };
        let left = std::time::Duration::from_secs_f64(left);
        ui.ctx().request_repaint_after(left);
    }
    if !visible {
        return;
    }

    let pointed = ui.rect_contains_pointer(footing.answer.union(room));
    let face = face(since, still);
    // The check stays though you point elsewhere, as you do to paste.
    if !(newest || pointed || focused || face.check) {
        return;
    }
    let palette = Palette::of(ui.ctx());
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(strength);
    let corner = radius(0.4);
    if response.is_pointer_button_down_on() {
        let pressed = mix(palette.control_hover, palette.foreground, 0.08);
        painter.rect_filled(button, corner, pressed);
    } else if response.hovered() {
        painter.rect_filled(button, corner, palette.control_hover);
    }
    if focused {
        focus_ring(&painter, button, corner, &palette);
    }
    let ink = palette.muted_foreground;
    // What was done is in the stronger ink, as in a step's line.
    let (glyph, stroke) = if face.check {
        (icons::CHECK, palette.foreground)
    } else {
        (icons::COPY, ink)
    };
    let square =
        Rect::from_center_size(button.center() + vec2(0.0, face.below), vec2(GLYPH, GLYPH));
    icons::paint(
        &painter,
        glyph,
        square,
        stroke.gamma_multiply(face.strength),
        false,
    );
    if (pointed || focused) && !details.is_empty() {
        let left = button.right() + SPACE_4;
        let small = font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular);
        let line = words::layout(ui, details, &small, (room.right() - left).max(0.0));
        let place = pos2(left, button.center().y - line.size().y / 2.0);
        painter.galley_with_override_text_color(place, line, ink.gamma_multiply(FAINT));
    }
    if response.hovered() {
        // The details describe the button, so the tooltip only shows.
        if copied {
            // A press closes the tooltip, and this one says it worked.
            Popup::from_response(&response)
                .kind(PopupKind::Tooltip)
                .gap(SPACE_4)
                .show(|ui| ui.label(label));
        } else {
            response.on_hover_ui(|ui| {
                ui.label(label);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_check_comes_at_once_and_gives_way_to_copy() {
        let at = |since: f64| face(Some(since), false);
        let rest = |check| Face {
            check,
            strength: 1.0,
            below: 0.0,
        };
        assert_eq!(face(None, false), rest(false));
        assert!(at(0.0).check, "a press shows on its first frame");
        for since in [CHECK_COMES, 1.0, CHECK_STAYS - 0.001] {
            assert_eq!(at(since), rest(true), "{since}");
        }
        for since in [CHECK_STAYS + CHANGE, 3600.0] {
            assert_eq!(at(since), rest(false), "{since}");
        }
        // It changes once each way, and never jumps from one frame to the
        // next.
        let seen: Vec<Face> = (0..240).map(|frame| at(f64::from(frame) / 120.0)).collect();
        let mut changes = 0;
        for pair in seen.windows(2) {
            if pair[0].check != pair[1].check {
                changes += 1;
                assert!(pair.iter().all(|face| face.strength < 0.1), "{pair:?}");
            } else {
                assert!(
                    (pair[1].strength - pair[0].strength).abs() < 0.15,
                    "{pair:?}"
                );
                assert!((pair[1].below - pair[0].below).abs() < 0.45, "{pair:?}");
            }
        }
        assert_eq!(changes, 1);
        // With less motion there is nothing in between.
        for frame in 0..240 {
            let since = f64::from(frame) / 120.0;
            assert_eq!(face(Some(since), true), rest(since < CHECK_STAYS));
        }
    }

    #[test]
    fn a_change_shows_from_its_start_to_its_end() {
        for before in [f64::NEG_INFINITY, -3600.0, -0.1, 0.0] {
            assert_eq!(eased(before), 0.0);
        }
        for after in [1.0, 1.1, 3600.0, f64::INFINITY] {
            assert_eq!(eased(after), 1.0);
        }
        let seen: Vec<f32> = (0..=100)
            .map(|part| eased(f64::from(part) / 100.0))
            .collect();
        assert!(seen.is_sorted());
    }
}

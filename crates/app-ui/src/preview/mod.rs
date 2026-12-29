//! The card that shows what a plugin does: a short looping clip of it in
//! use, over a few lines about it. A small information button opens it,
//! on hover, on focus and on a click.
//!
//! A clip isn't a recording. [`clips`] paints each one from the app's own
//! colors, fonts and icons as a function of the time since the card
//! opened, so it follows the appearance and the language, stays sharp at
//! any scale and adds nothing to the download. It paints only while its
//! card shows, and a closed card costs nothing.

mod clips;
mod stage;

use egui::{
    Area, Context, Id, Order, Pos2, Rect, Response, Sense, Shape, Ui, Vec2, WidgetInfo,
    accesskit::Role, pos2, vec2,
};

use crate::{
    common::{focus_ring, focus_visible},
    icons,
    theme::{
        BODY_SIZE, ICON_SMALL, Palette, SPACE_8, SPACE_12, SPACE_16, control_sm_radius,
        popover_frame, prefers_reduced_motion,
    },
};
pub(crate) use clips::Clip;

/// How long the pointer rests on the button before the card opens. With a
/// card already open, the next one opens at once.
const DELAY: f64 = 0.25;

/// How long the card waits for the pointer to cross from the button.
const GRACE: f64 = 0.3;

/// How long the card takes to arrive.
const ARRIVE: f32 = 0.16;

/// The information button's side.
const BUTTON: f32 = 24.0;

/// The clip's room beside its text in a window too short for one above
/// the other, as a share of its full size.
const SHORT_CLIP: f32 = 0.75;
const SHORT_TEXT: f32 = 200.0;

/// Which card shows, kept between frames.
#[derive(Debug, Clone, Copy, Default)]
struct State {
    /// The button the pointer rests on, and since when.
    resting: Option<(Id, f64)>,
    open: Option<Open>,
    /// The button Escape closed, which stays closed until the pointer
    /// leaves it.
    dismissed: Option<Id>,
}

#[derive(Debug, Clone, Copy)]
struct Open {
    button: Id,
    clip: Clip,
    since: f64,
    /// When the pointer or the focus last was on the button or the card.
    held: f64,
    card: Rect,
}

fn state_id() -> Id {
    Id::unique("preview-card")
}

fn state(ctx: &Context) -> State {
    ctx.data(|data| data.get_temp(state_id()))
        .unwrap_or_default()
}

fn keep(ctx: &Context, state: State) {
    ctx.data_mut(|data| data.insert_temp(state_id(), state));
}

/// Close the card at once, as when its screen goes.
pub(crate) fn close(ctx: &Context) {
    ctx.data_mut(|data| data.remove_temp::<State>(state_id()));
}

/// Whether a card shows.
pub(crate) fn is_open(ctx: &Context) -> bool {
    state(ctx).open.is_some()
}

fn clear_id() -> Id {
    Id::unique("preview-card-yields")
}

/// Close the card as soon as the pointer comes over `button`, which the
/// card may cover part of in a small window.
pub(crate) fn yield_to(ctx: &Context, button: Rect) {
    ctx.data_mut(|data| data.insert_temp(clear_id(), button));
}

/// The clip whose card shows, and where.
#[cfg(test)]
pub(crate) fn shown(ctx: &Context) -> Option<(Clip, Rect)> {
    state(ctx).open.map(|open| (open.clip, open.card))
}

/// Close the card on Escape, before anything under it hears the key.
/// Call it before the screen reads its own keys.
pub(crate) fn take_escape(ctx: &Context) -> bool {
    let mut state = state(ctx);
    let Some(open) = state.open else {
        return false;
    };
    let pressed =
        ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if pressed {
        state.open = None;
        state.dismissed = Some(open.button);
        keep(ctx, state);
    }
    pressed
}

/// The information button for `clip`, named `label`, centered at
/// `center`. `about` is what its card says, which a screen reader hears
/// from the button. The card keeps clear of `row`, the row it explains,
/// and opens beside `panel`, the panel that holds the row, when it fits.
pub(crate) fn info_button(
    ui: &mut Ui,
    center: Pos2,
    clip: Clip,
    label: &str,
    about: &str,
    row: Rect,
    panel: Rect,
) -> Response {
    let rect = Rect::from_center_size(center, Vec2::splat(BUTTON));
    let response = ui.interact(rect, ui.scope_id().with(("about", clip)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_description(about));
    let ctx = ui.ctx().clone();
    let palette = Palette::of(&ctx);
    let mut state = state(&ctx);
    let id = response.id;
    let now = ui.input(|input| input.time);
    let hovered = response.hovered();
    let focused = response.has_focus() && focus_visible(&ctx);

    if !hovered && !focused && state.dismissed == Some(id) {
        state.dismissed = None;
    }
    let mut wanted = response.clicked() || (response.gained_focus() && focus_visible(&ctx));
    if hovered && state.dismissed != Some(id) {
        let since = match state.resting {
            Some((resting, since)) if resting == id => since,
            _ => now,
        };
        state.resting = Some((id, since));
        if state.open.is_some() || now - since >= DELAY {
            wanted = true;
        } else {
            let left = DELAY - (now - since);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
    } else if state.resting.is_some_and(|(resting, _)| resting == id) {
        state.resting = None;
    }
    if wanted && state.open.is_none_or(|open| open.button != id) {
        state.dismissed = None;
        state.open = Some(Open {
            button: id,
            clip,
            since: now,
            held: now,
            card: Rect::NOTHING,
        });
    }
    let open = state.open.is_some_and(|open| open.button == id);
    if ui.is_rect_visible(rect) {
        if response.has_focus() {
            focus_ring(ui.painter(), rect, control_sm_radius(), &palette);
        }
        let color = if hovered || open {
            palette.foreground
        } else {
            palette.muted_foreground.gamma_multiply(0.75)
        };
        let glyph = Rect::from_center_size(center, Vec2::splat(ICON_SMALL));
        icons::paint(ui.painter(), icons::INFO, glyph, color, false);
    }
    if let Some(open) = &mut state.open
        && open.button == id
    {
        if hovered || focused {
            open.held = now;
        }
        if show(&ctx, open, about, row, panel, now) {
            ctx.request_repaint();
        } else {
            state.open = None;
        }
    }
    keep(&ctx, state);
    response
}

/// Draw the card `open`. Returns whether it stays.
fn show(ctx: &Context, open: &mut Open, about: &str, row: Rect, panel: Rect, now: f64) -> bool {
    let window = ctx.content_rect().shrink(SPACE_12);
    let palette = Palette::of(ctx);
    let inset = SPACE_12;
    let text = |width: f32| {
        let font = crate::theme::font(ctx, BODY_SIZE, crate::theme::Weight::Regular);
        ctx.fonts_mut(|fonts| fonts.layout(about.to_owned(), font, palette.foreground, width))
    };
    let tall = {
        let text = text(stage::SIZE.x - SPACE_8);
        let height = stage::SIZE.y + text.size().y + inset * 3.0 + TEXT_INSET;
        (vec2(stage::SIZE.x + inset * 2.0, height), text)
    };
    let short = {
        let text = text(SHORT_TEXT);
        let clip = stage::SIZE * SHORT_CLIP;
        let size = vec2(
            clip.x + SPACE_16 + SHORT_TEXT + inset * 2.0,
            clip.y.max(text.size().y) + inset * 2.0,
        );
        (size, text)
    };
    let (rect, text, scale) = match place(tall.0, window, row, panel) {
        Some(rect) => (rect, tall.1, 1.0),
        None => (
            place(short.0, window, row, panel)
                .unwrap_or_else(|| Rect::from_min_size(window.min, short.0)),
            short.1,
            SHORT_CLIP,
        ),
    };
    open.card = rect;
    let still = prefers_reduced_motion(ctx);
    let age = (now - open.since) as f32;
    let arrived = if still {
        1.0
    } else {
        egui::emath::easing::cubic_out((age / ARRIVE).clamp(0.0, 1.0))
    };
    let toward_row = (row.center() - rect.center()).normalized();
    let shown = rect.translate(toward_row * (1.0 - arrived) * SPACE_8);
    Area::new(state_id())
        .order(Order::Tooltip)
        .fixed_pos(shown.min)
        .constrain(false)
        .sense(Sense::hover())
        .show(ctx, |ui| {
            ui.set_opacity(arrived);
            // Nothing in the card is a widget: the button carries its text
            // for a screen reader, and the clip has nothing to say to one.
            let (area, _) = ui.allocate_exact_size(shown.size(), Sense::hover());
            let frame = popover_frame(ctx);
            ui.painter().add(Shape::from(
                frame.shadow.as_shape(area, frame.corner_radius),
            ));
            ui.painter().rect(
                area,
                frame.corner_radius,
                palette.surface,
                frame.stroke,
                egui::StrokeKind::Outside,
            );
            let clip = Rect::from_min_size(area.min + Vec2::splat(inset), stage::SIZE * scale);
            let time = if still {
                None
            } else {
                Some((age - ARRIVE).max(0.0))
            };
            clips::paint(ui, clip, open.clip, time);
            let at = if scale == 1.0 {
                pos2(clip.left() + TEXT_INSET, clip.bottom() + inset)
            } else {
                pos2(
                    clip.right() + SPACE_16,
                    area.center().y - text.size().y / 2.0,
                )
            };
            ui.painter().galley(at, text, palette.foreground);
        });
    let over = ctx.input(|input| {
        input
            .pointer
            .hover_pos()
            .is_some_and(|at| rect.expand(SPACE_8).contains(at))
    });
    if over {
        open.held = now;
    }
    let button: Option<Rect> = ctx.data(|data| data.get_temp(clear_id()));
    let yields = button.is_some_and(|button| {
        let pointer = ctx.input(|input| input.pointer.hover_pos());
        pointer.is_some_and(|at| button.contains(at) && !row.contains(at))
    });
    let pressed_elsewhere =
        ctx.input(|input| input.pointer.any_pressed()) && !over && open.held < now;
    !yields && !pressed_elsewhere && now - open.held <= GRACE
}

/// How far in from the clip's edge its text starts.
const TEXT_INSET: f32 = crate::theme::SPACE_4;

/// Where a card `size` large fits in `window` without covering `row`:
/// beside `panel`, on the side its button is on first, else under or over
/// the row.
fn place(size: Vec2, window: Rect, row: Rect, panel: Rect) -> Option<Rect> {
    if size.y > window.height() || size.x > window.width() {
        return None;
    }
    let y = (row.center().y - size.y / 2.0).clamp(window.top(), window.bottom() - size.y);
    let gap = SPACE_12;
    let before = pos2(panel.left() - gap - size.x, y);
    if before.x >= window.left() {
        return Some(Rect::from_min_size(before, size));
    }
    let after = pos2(panel.right() + gap, y);
    if after.x + size.x <= window.right() {
        return Some(Rect::from_min_size(after, size));
    }
    let x = (panel.center().x - size.x / 2.0).clamp(window.left(), window.right() - size.x);
    let gap = SPACE_8;
    if row.bottom() + gap + size.y <= window.bottom() {
        return Some(Rect::from_min_size(pos2(x, row.bottom() + gap), size));
    }
    (row.top() - gap - size.y >= window.top())
        .then(|| Rect::from_min_size(pos2(x, row.top() - gap - size.y), size))
}

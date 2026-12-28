//! The cards in the window's bottom right corner: the current notice, and
//! above it the restart an update waits for. They float over the page and
//! take no room in it.
//!
//! A card covers nothing you need while you type or answer: it sits above a
//! message field or the small field you write in when it would cover one,
//! and a dialog moves out of its way.

use app_core::NoticeKind;
use egui::{
    Align, Area, Context, FontId, Id, Label, LayerId, Layout, Order, Rect, Response, Ui, UiBuilder,
    Vec2,
    accesskit::{Live, Role},
    pos2, vec2,
};

use crate::{
    NouraUi,
    common::{Btn, NodeBounds, Size, TITLE_BAR_HEIGHT, Variant, mix},
    theme::{
        BODY_SIZE, HAIRLINE, Palette, SPACE_2, SPACE_6, SPACE_8, SPACE_12, SPACE_16, SPACE_24,
        SPACE_48, SUPPORTING_SIZE, Weight, font, toast_frame,
    },
};

/// How wide a card is, with its border.
const WIDTH: f32 = 356.0;

/// From a card's edge to what's in it: its border, then its padding.
const EDGE: f32 = HAIRLINE + SPACE_16;

/// The space between two cards, and from a card to a field or a dialog.
const GAP: f32 = SPACE_12;

/// The least width a card's text keeps beside its buttons, which go under
/// it when there's less.
const TEXT_WIDTH: f32 = 112.0;

/// The height a dialog keeps over the cards. A second card that would take
/// from it waits.
const DIALOG_HEIGHT: f32 = 240.0;

/// The tallest field you write in that cards keep off. In a taller one, as
/// a note's text, you scroll.
const FIELD_HEIGHT: f32 = 120.0;

/// What a window remembers of its cards between passes.
#[derive(Clone, Default)]
struct Held {
    /// The room the cards take together, while there are any.
    cards: Option<Rect>,
    /// The message fields that drew in the pass `pass`.
    fields: Vec<Rect>,
    pass: u64,
    /// The field you write in.
    writing: Option<Rect>,
    /// A dialog has no room to move out of the cards' way, so it covers
    /// them.
    blocked: bool,
    /// The cards showed with a dialog, over which they're another layer.
    /// Changing layers mustn't fade them in again.
    layered: bool,
}

/// Windows share egui's memory, so each keeps its own.
fn held_id(ctx: &Context) -> Id {
    Id::unique(("toasts", ctx.viewport_id()))
}

fn held(ctx: &Context) -> Held {
    let id = held_id(ctx);
    ctx.data(|data| data.get_temp(id)).unwrap_or_default()
}

/// Keep the cards off the message field at `rect`, which drew this pass.
pub(crate) fn keep_off(ctx: &Context, rect: Rect) {
    let (id, pass) = (held_id(ctx), ctx.cumulative_pass_nr());
    ctx.data_mut(|data| {
        let held = data.get_temp_mut_or_default::<Held>(id);
        if held.pass != pass {
            held.pass = pass;
            held.fields.clear();
        }
        held.fields.push(rect);
    });
}

/// The window's height as a centered dialog `width` wide can use it: less
/// what's under the top of the cards when they'd meet.
pub(crate) fn height_for_dialog(ctx: &Context, width: f32) -> f32 {
    let window = ctx.content_rect();
    match held(ctx).cards {
        Some(cards) if window.center().x + width / 2.0 > cards.left() - GAP => {
            cards.top() - GAP + SPACE_24 - window.top()
        }
        _ => window.height(),
    }
}

/// `dialog`, moved up as far as it takes to clear the cards.
pub(crate) fn clear_of_cards(ctx: &Context, dialog: Rect) -> Rect {
    let Some(cards) = held(ctx).cards else {
        return dialog;
    };
    let over = dialog.bottom() - (cards.top() - GAP);
    if over <= 0.0 || dialog.right() <= cards.left() - GAP {
        return dialog;
    }
    let room = dialog.top() - ctx.content_rect().top() - SPACE_8;
    dialog.translate(vec2(0.0, -over.min(room).max(0.0)))
}

/// Note where a dialog drew. When it still meets the cards, they go behind
/// it, so they cover none of its buttons.
pub(crate) fn dialog_drew(ctx: &Context, dialog: Rect) {
    let held = held(ctx);
    // What's at the dialog's edge is its padding.
    let inside = dialog.shrink(SPACE_16);
    if held.blocked || !held.cards.is_some_and(|cards| cards.intersects(inside)) {
        return;
    }
    let id = held_id(ctx);
    ctx.data_mut(|data| data.get_temp_mut_or_default::<Held>(id).blocked = true);
    ctx.request_repaint();
}

/// Draw the cards. Call this after the page, which says where its message
/// fields are, and before the dialogs over it.
pub(crate) fn show(state: &mut NouraUi, ui: &Ui) {
    let ctx = ui.ctx();
    let before = held(ctx);
    let mut corner = Corner::new(ctx, &before);
    notice(state, ui, &mut corner);
    crate::updates::restart_offer(ui, &mut state.app, &mut corner);
    let cards = corner.cards;
    let layered = cards.is_some() && (before.layered || corner.over_dialog);
    let id = held_id(ctx);
    ctx.data_mut(|data| {
        let held = data.get_temp_mut_or_default::<Held>(id);
        held.cards = cards;
        held.writing = corner.writing;
        held.blocked = false;
        held.layered = layered;
    });
    if cards != before.cards {
        // A dialog that drew before them moves out of their way.
        ctx.request_repaint();
    }
}

/// A card message's color: red for a problem, muted otherwise.
fn message_color(palette: &Palette, problem: bool) -> egui::Color32 {
    if problem {
        palette.destructive
    } else {
        palette.muted_foreground
    }
}

/// What a card says, before its buttons.
pub(crate) struct Toast<'a> {
    pub(crate) id: &'static str,
    pub(crate) title: &'a str,
    /// Under the title, or empty.
    pub(crate) message: &'a str,
    pub(crate) role: Role,
    pub(crate) live: Live,
    /// Whether the message says why the update couldn't be finished, in red.
    pub(crate) problem: bool,
}

/// The window's corner, as its cards fill it from the bottom up.
pub(crate) struct Corner {
    window: Rect,
    /// Where the next card ends.
    bottom: f32,
    /// How high a second card can go.
    top: f32,
    fields: Vec<Rect>,
    /// The field you write in, among `fields`.
    writing: Option<Rect>,
    /// A dialog shows, over the cards or under them.
    over_dialog: bool,
    /// The dialog the cards sit on.
    dialog: Option<LayerId>,
    fade_in: bool,
    cards: Option<Rect>,
}

impl Corner {
    fn new(ctx: &Context, held: &Held) -> Self {
        let window = ctx.content_rect();
        let modal = ctx.memory(|memory| memory.top_modal_layer());
        // Pressing a card's button takes the keyboard from the field, which
        // mustn't move the button away before you let go.
        let pointed = held.cards.is_some_and(|cards| {
            ctx.pointer_latest_pos()
                .is_some_and(|pointer| cards.contains(pointer))
        });
        let writing = if pointed {
            held.writing
        } else {
            // Its text, and the frame around that.
            ctx.output(|output| output.ime.map(|ime| ime.rect.expand(SPACE_8)))
                .filter(|field| field.height() <= FIELD_HEIGHT)
        };
        // You can't write in a page under a dialog, which needs the room.
        let mut fields = Vec::new();
        if modal.is_none() {
            if held.pass == ctx.cumulative_pass_nr() {
                fields.clone_from(&held.fields);
            }
            fields.extend(writing);
        }
        let top = match modal {
            Some(_) => DIALOG_HEIGHT + GAP + SPACE_8,
            None => TITLE_BAR_HEIGHT,
        };
        Self {
            window,
            bottom: window.bottom() - SPACE_24,
            top: window.top() + top,
            fields,
            writing,
            over_dialog: modal.is_some(),
            dialog: modal.filter(|_| !held.blocked),
            fade_in: !held.layered && modal.is_none(),
            cards: None,
        }
    }

    /// Where a card of `size` goes: above the last one, and above each
    /// field it would cover.
    fn place(&self, size: Vec2) -> Rect {
        let right = self.window.right() - SPACE_24;
        let mut card = Rect::from_min_max(
            pos2(right - size.x, self.bottom - size.y),
            pos2(right, self.bottom),
        );
        // Each turn moves it up, so this ends.
        while let Some(field) = self.fields.iter().find(|field| {
            field.left() < card.right()
                && card.left() < field.right()
                && field.top() - GAP < card.bottom()
                && card.top() < field.bottom() + GAP
        }) {
            card = card.translate(vec2(0.0, field.top() - GAP - card.bottom()));
        }
        card
    }

    /// Draw `toast` with `buttons` at its end. Returns the card's response
    /// and each button's, or `None` when a card is there already and this
    /// one has no room over it.
    pub(crate) fn show(
        &mut self,
        ui: &Ui,
        toast: &Toast<'_>,
        buttons: Vec<Btn<'_>>,
    ) -> Option<(Response, Vec<Response>)> {
        let ctx = ui.ctx();
        let palette = Palette::of(ctx);
        let width = WIDTH.min(self.window.width() - SPACE_48) - 2.0 * EDGE;
        let gap = SPACE_6; // half-step: the parts of a small card
        let taken: f32 = buttons.iter().map(|button| button.measure(ui) + gap).sum();
        let beside = width - taken >= TEXT_WIDTH;
        let text_width = if beside { width - taken } else { width };
        let words = |text: &str, font: FontId, color| {
            let text = text.to_owned();
            ui.painter().layout(text, font, color, text_width)
        };
        let title = words(
            toast.title,
            font(ctx, BODY_SIZE, Weight::Medium),
            palette.foreground,
        );
        let message = (!toast.message.is_empty()).then(|| {
            let font = font(ctx, SUPPORTING_SIZE, Weight::Regular);
            words(toast.message, font, message_color(&palette, toast.problem))
        });
        let under = message.as_ref().map_or(0.0, |text| SPACE_2 + text.size().y); // half-step: a card's title and message
        let text = vec2(text_width, title.size().y + under);
        let button = Size::Xs.height();
        let height = if beside {
            text.y.max(button)
        } else {
            text.y + SPACE_12 + button
        };
        let card = self.place(vec2(width, height) + Vec2::splat(2.0 * EDGE));
        if self.cards.is_some() && card.top() < self.top {
            return None;
        }

        // A menu opens over a card, and a card shows over a dialog.
        let id = Id::unique(toast.id);
        let order = match self.dialog {
            Some(dialog) => {
                let layer = LayerId::new(Order::Foreground, id);
                ctx.memory_mut(|memory| memory.areas_mut().set_sublayer(dialog, layer));
                Order::Foreground
            }
            None => Order::Middle,
        };
        let area = Area::new(id)
            .order(order)
            .fixed_pos(card.min)
            .fade_in(self.fade_in)
            .show(ctx, |ui| {
                let builder = UiBuilder::new().accessibility_role(toast.role);
                let draw = |ui: &mut Ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
                    let text_top = if beside {
                        rect.center().y - text.y / 2.0
                    } else {
                        rect.top()
                    };
                    let mut lines = ui.new_child(
                        UiBuilder::new()
                            .max_rect(Rect::from_min_size(pos2(rect.left(), text_top), text))
                            .layout(Layout::top_down(Align::Min)),
                    );
                    lines.spacing_mut().item_spacing.y = SPACE_2; // half-step: a card's title and message
                    let title = lines.add(Label::new(title));
                    // Screen readers speak only text marked live.
                    ctx.accesskit_node_builder(title.id, |node| node.set_live(toast.live));
                    if let Some(message) = message {
                        let message = lines.add(Label::new(message));
                        // Polite even for a problem, so it follows the title
                        // instead of cutting it off.
                        ctx.accesskit_node_builder(message.id, |node| node.set_live(Live::Polite));
                    }
                    let middle = if beside {
                        rect.center().y
                    } else {
                        rect.bottom() - button / 2.0
                    };
                    let row = Rect::from_min_max(
                        pos2(rect.right() - (taken - gap), middle - button / 2.0),
                        pos2(rect.right(), middle + button / 2.0),
                    );
                    let mut row = ui.new_child(
                        UiBuilder::new()
                            .max_rect(row)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    row.spacing_mut().item_spacing.x = gap;
                    buttons
                        .into_iter()
                        .map(|button| button.show(&mut row))
                        .collect::<Vec<_>>()
                };
                ui.bounded_scope(builder, |ui| toast_frame(ctx).show(ui, draw).inner)
                    .inner
            });
        self.bottom = card.top() - GAP;
        self.cards = Some(self.cards.map_or(card, |cards| cards | card));
        Some((area.response, area.inner))
    }
}

/// A card's button: small, and quiet unless it's the `main` one.
pub(crate) fn button<'a>(ctx: &Context, label: &'a str, main: bool) -> Btn<'a> {
    let button = Btn::new(label).size(Size::Xs);
    if main {
        return button.variant(Variant::Default);
    }
    let palette = Palette::of(ctx);
    button.variant(Variant::Ghost).fill(quiet_fill(&palette))
}

/// What a quiet button has behind its label.
fn quiet_fill(palette: &Palette) -> egui::Color32 {
    mix(palette.surface, palette.foreground, 0.08)
}

/// What a notice's button does.
enum NoticeAct {
    RemoveRecent(String),
    Undo,
    CopyText(String),
    CreateNote,
    Review(&'static str),
    Dismiss,
}

/// The current notice, if any: its title and message, with Remove from
/// recents, Undo, Copy text or Create when the notice offers it, and
/// Dismiss. One that goes by itself waits while you point at it, while one
/// of its buttons has the keyboard, and while you're in another window.
fn notice(state: &mut NouraUi, ui: &Ui, corner: &mut Corner) {
    let lang = state.app.lang();
    let Some(notice) = state.app.notice().cloned() else {
        return;
    };
    let busy = state.app.is_busy();
    // A problem interrupts a screen reader; a finished action waits its
    // turn.
    let (role, live) = match notice.kind {
        NoticeKind::Problem => (Role::Alert, Live::Assertive),
        NoticeKind::Done | NoticeKind::Waiting => (Role::Status, Live::Polite),
    };
    let mut acts = Vec::new();
    let mut buttons = Vec::new();
    let mut offer = |act: NoticeAct, label: &'static str| {
        let main = !matches!(act, NoticeAct::Dismiss);
        let waits = matches!(act, NoticeAct::RemoveRecent(_) | NoticeAct::CreateNote);
        acts.push(act);
        buttons.push(button(ui.ctx(), label, main).enabled(!(waits && busy)));
    };
    if let Some(workspace_id) = notice.remove_recent.clone() {
        offer(
            NoticeAct::RemoveRecent(workspace_id),
            lang.pick(
                "Remove from recents",
                "Retirer des récents",
                "Quitar de recientes",
            ),
        );
    }
    if state.app.notice_undoes() {
        offer(NoticeAct::Undo, lang.pick("Undo", "Annuler", "Deshacer"));
    }
    if let Some(text) = state.app.notice_text() {
        offer(
            NoticeAct::CopyText(text.to_owned()),
            lang.pick("Copy text", "Copier le texte", "Copiar texto"),
        );
    }
    if notice.create_note.is_some() {
        offer(NoticeAct::CreateNote, lang.pick("Create", "Créer", "Crear"));
    }
    if let Some(page) = notice.settings_page {
        offer(
            NoticeAct::Review(page),
            lang.pick("Review", "Vérifier", "Revisar"),
        );
    }
    offer(
        NoticeAct::Dismiss,
        lang.pick("Dismiss", "Ignorer", "Descartar"),
    );
    let toast = Toast {
        id: "notice",
        title: &notice.title,
        message: &notice.message,
        role,
        live,
        problem: false,
    };
    let Some((card, pressed)) = corner.show(ui, &toast, buttons) else {
        return;
    };
    let focused = pressed.iter().any(Response::has_focus);
    let act = acts
        .into_iter()
        .zip(&pressed)
        .find_map(|(act, button)| button.clicked().then_some(act));
    match act {
        Some(NoticeAct::RemoveRecent(workspace_id)) => state.app.remove_recent(&workspace_id),
        Some(NoticeAct::Undo) => state.app.undo_notice(),
        Some(NoticeAct::CopyText(text)) => {
            ui.ctx().copy_text(text);
            state.app.dismiss_notice();
        }
        Some(NoticeAct::CreateNote) => state.app.create_linked_note(),
        Some(NoticeAct::Review(page)) => {
            state.app.dismiss_notice();
            state.app.open_settings_at(page);
        }
        Some(NoticeAct::Dismiss) => state.app.dismiss_notice(),
        None => {}
    }
    let pointed = ui.ctx().rect_contains_pointer(card.layer_id, card.rect);
    let (now, away) = ui.input(|input| (input.time, !input.focused));
    let now = std::time::Duration::from_secs_f64(now.max(0.0));
    if let Some(left) = state.app.tick_notice(now, pointed || focused || away) {
        ui.ctx().request_repaint_after(left);
    } else if state.app.notice().is_none() {
        // It just went: draw without it.
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: egui::Color32) -> f32 {
        let color = egui::Rgba::from(color);
        0.2126 * color.r() + 0.7152 * color.g() + 0.0722 * color.b()
    }

    fn contrast(one: egui::Color32, other: egui::Color32) -> f32 {
        let (one, other) = (luminance(one) + 0.05, luminance(other) + 0.05);
        one.max(other) / one.min(other)
    }

    #[test]
    fn a_problem_message_is_red_and_others_are_muted() {
        for palette in [Palette::light(), Palette::dark()] {
            assert_eq!(message_color(&palette, true), palette.destructive);
            assert_eq!(message_color(&palette, false), palette.muted_foreground);
            assert_ne!(palette.destructive, palette.muted_foreground);
        }
    }

    #[test]
    fn a_card_s_words_stand_out_from_what_s_behind_them() {
        for palette in [Palette::light(), Palette::dark()] {
            let quiet = quiet_fill(&palette);
            for (ink, behind) in [
                (palette.foreground, palette.surface),
                (palette.muted_foreground, palette.surface),
                (palette.foreground, quiet),
                (palette.primary_foreground, palette.primary),
            ] {
                let ratio = contrast(ink, behind);
                println!("{ink:?} on {behind:?}: {ratio:.1}");
                assert!(ratio >= 4.5, "{ink:?} on {behind:?}: {ratio}");
            }
        }
    }
}

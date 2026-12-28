//! Waiting for you, as Noura draws it wherever it shows: on Orbs Home and
//! any other plugin page that places it, and in the Inbox. A page where you
//! write to a chat or an Orb lists only what waits in it, without a question
//! its conversation shows. Each item is a card: the Orb's avatar, what it wants, the Orb, the run and when it
//! asked, then its buttons. `app-core` builds the list and answers every
//! button, so no plugin can draw or press one.

use app_core::{
    App, ItemStatus, PluginColor, ViewKind, ViewNode, WaitingAction, WaitingItem, WaitingKind,
    WaitingScope,
};
use egui::{Frame, Label, RichText, Stroke, Ui, UiBuilder, accesskit::Role, vec2};

use crate::{
    common::{Btn, NodeBounds, Size, Variant},
    presses::Presses,
    theme::{
        BODY_SIZE, HAIRLINE, Palette, SPACE_4, SPACE_8, SPACE_12, SPACE_16, Weight, card_radius,
        font, surface_shadow,
    },
};

/// Where this window drew Waiting for you in a frame, so that nothing it
/// lists sends a notification.
#[derive(Clone, Default)]
struct Drawn {
    frame: u64,
    scopes: Vec<WaitingScope>,
}

/// Note that Waiting for you drew with `scope` in this window this frame.
fn note_drawn(ui: &Ui, scope: &WaitingScope) {
    let frame = ui.ctx().cumulative_frame_nr();
    ui.ctx().data_mut(|data| {
        let drawn = data.get_temp_mut_or_default::<Drawn>(egui::Id::unique("waiting-drawn"));
        if drawn.frame != frame {
            *drawn = Drawn {
                frame,
                scopes: Vec::new(),
            };
        }
        if !drawn.scopes.contains(scope) {
            drawn.scopes.push(scope.clone());
        }
    });
}

/// Where Waiting for you drew in this window this frame or the last.
pub(crate) fn drawn(ctx: &egui::Context) -> Vec<WaitingScope> {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|data| data.get_temp::<Drawn>(egui::Id::unique("waiting-drawn")))
        .filter(|drawn| drawn.frame + 1 >= frame)
        .map(|drawn| drawn.scopes)
        .unwrap_or_default()
}

/// The dot in Chat's and Orbs' sidebar beside `row`, a chat or an Orb that
/// something waits in, when its plugin gave it none.
pub(crate) fn sidebar_mark(app: &App, page: &str, row: &str) -> Option<ItemStatus> {
    if !matches!(page, app_core::CHAT_PAGE | app_core::ORBS_PAGE) {
        return None;
    }
    let waits = app.waiting().iter().any(|item| item.waits_in(row));
    waits.then(|| ItemStatus {
        label: title(app.lang()).to_owned(),
        color: PluginColor::Orange,
    })
}

fn title(lang: app_core::i18n::Lang) -> &'static str {
    lang.pick("Waiting for you", "En attente", "Esperando tu respuesta")
}

/// Whether a conversation among `nodes` shows the question `item` asks.
fn asked_in(nodes: &[ViewNode], item: &WaitingItem) -> bool {
    let WaitingKind::Question { text, .. } = &item.kind else {
        return false;
    };
    nodes
        .iter()
        .filter(|node| matches!(node.kind, ViewKind::Conversation { .. }))
        .flat_map(|conversation| &conversation.children)
        .any(|node| matches!(&node.kind, ViewKind::Markdown(shown) if shown.trim() == text.trim()))
}

/// Waiting for you: its heading with the count, then a card per item that
/// `scope` lists, newest first, but not a question that a conversation
/// `beside` it shows already. Draws nothing while nothing else waits.
pub(crate) fn list(ui: &mut Ui, app: &mut App, scope: &WaitingScope, beside: &[ViewNode]) {
    let lang = app.lang();
    // A question the conversation shows is on screen too, so it sends no
    // notification either.
    note_drawn(ui, scope);
    let mut items = app.waiting();
    items.retain(|item| scope.lists(item) && !asked_in(beside, item));
    if items.is_empty() {
        return;
    }
    let title = title(lang);
    let count = u32::try_from(items.len()).ok();
    crate::plugin_view::section_header_with_icon(ui, title, count, None, Some(crate::icons::AI));
    let details: Vec<String> = items.iter().map(|item| app.waiting_detail(item)).collect();
    let mut pressed = None;
    // The sheet covers the cards, so they appear again as it closes.
    let covered = app.approval_sheet().is_some();
    let builder = UiBuilder::new()
        .accessibility_role(Role::List)
        .accessibility_label(title);
    // Every card takes the list's width, measured once, as a card's border
    // would widen the room the next one measures.
    let width = ui.available_width();
    ui.bounded_scope(builder, |ui| {
        ui.spacing_mut().item_spacing.y = SPACE_8;
        let start = ui.min_rect().min.to_vec2();
        let ids: Vec<&String> = items.iter().map(|item| &item.id).collect();
        let place = ui.scope_id().with("presses");
        let last = ui.data(|data| data.get_temp(place));
        let list = Presses::show(last, ui.ctx(), place.with(ids));
        ui.data_mut(|data| data.insert_temp(place, list));
        let kept = list.has_settled(ui.ctx());
        for (item, detail) in items.iter().zip(&details) {
            let shown = ui.push_id(&item.id, |ui| {
                let action = card(ui, item, detail, width, lang);
                (ui.scope_id().with("presses"), action)
            });
            let (place, action) = shown.inner;
            let last = ui.data(|data| data.get_temp(place));
            let question = place.with(covered);
            let screen = shown.response.rect;
            let rect = screen.translate(-start);
            let presses = Presses::show_at(last, ui.ctx(), question, rect, screen, kept);
            ui.data_mut(|data| data.insert_temp(place, presses));
            if let Some(action) = action
                && presses.count()
            {
                pressed = Some((item.clone(), action));
            }
        }
    });
    if let Some((item, action)) = pressed {
        app.answer_waiting(&item, &action);
    }
}

/// One item's card, `width` wide border included. Returns the action you
/// pressed.
fn card(
    ui: &mut Ui,
    item: &WaitingItem,
    detail: &str,
    width: f32,
    lang: app_core::i18n::Lang,
) -> Option<WaitingAction> {
    let palette = Palette::of(ui.ctx());
    let line = item.line_in(lang);
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(format!("{line}, {}", item.orb.name));
    let mut pressed = None;
    let border = Stroke::new(HAIRLINE, palette.border);
    let dark = ui.visuals().dark_mode;
    ui.bounded_scope(builder, |ui| {
        Frame::new()
            .fill(palette.surface)
            .stroke(border)
            .corner_radius(card_radius())
            .inner_margin(crate::theme::margin_xy(SPACE_16, SPACE_12))
            .shadow(surface_shadow(dark))
            .show(ui, |ui| {
                let inner = (width - 2.0 * (SPACE_16 + border.width)).max(0.0);
                ui.set_width(inner);
                ui.set_max_width(inner);
                let actions = item.actions();
                // A review or a limit has one button, at the end of its
                // lines; the others put theirs under them.
                let inline = matches!(
                    item.kind,
                    WaitingKind::Review { .. } | WaitingKind::Limit { .. }
                );
                let avatar_side = crate::plugin_view::SMALL_AVATAR * 2.0;
                // Each inline button sits a gap after what comes before it.
                let end_room = if inline {
                    actions
                        .iter()
                        .map(|action| button(action, lang).measure(ui) + SPACE_8)
                        .sum::<f32>()
                } else {
                    0.0
                };
                let text_width = (inner - avatar_side - SPACE_12 - end_room).max(0.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_12;
                    avatar(ui, item);
                    ui.vertical(|ui| {
                        ui.set_width(text_width);
                        ui.spacing_mut().item_spacing.y = SPACE_4;
                        ui.add(
                            Label::new(
                                RichText::new(&line)
                                    .font(font(ui.ctx(), BODY_SIZE, Weight::Medium))
                                    .color(palette.foreground),
                            )
                            .wrap(),
                        );
                        crate::common::muted(ui, detail);
                        if let WaitingKind::Proposal { proposal } = &item.kind {
                            ui.add_space(SPACE_4);
                            Frame::new()
                                .fill(palette.muted)
                                .corner_radius(egui::CornerRadius::same(6))
                                .inner_margin(crate::theme::margin_xy(SPACE_8, SPACE_8))
                                .show(ui, |ui| {
                                    ui.add(
                                        Label::new(
                                            RichText::new(&proposal.diff)
                                                .monospace()
                                                .size(BODY_SIZE - 1.0)
                                                .color(palette.foreground),
                                        )
                                        .wrap(),
                                    );
                                });
                        }
                        if !inline {
                            ui.add_space(SPACE_4);
                            pressed = buttons(ui, &actions, text_width, lang);
                        }
                    });
                    if inline {
                        // The room left, its button at the end, centered on
                        // the two lines.
                        let room = ui.available_width();
                        let lines = ui.min_rect().height();
                        ui.allocate_ui_with_layout(
                            vec2(room, lines),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = SPACE_8;
                                for action in actions.iter().rev() {
                                    if button(action, lang).show(ui).clicked() {
                                        pressed = Some(action.clone());
                                    }
                                }
                            },
                        );
                    }
                });
            });
    });
    pressed
}

/// The Orb's avatar at the top of a card.
fn avatar(ui: &mut Ui, item: &WaitingItem) {
    let size = crate::plugin_view::SMALL_AVATAR * 2.0;
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        crate::plugin_view::paint_avatar(
            ui,
            rect.center(),
            crate::plugin_view::SMALL_AVATAR,
            &item.orb.avatar,
            Some(&item.orb.name),
        );
    }
}

/// An action's button: Allow stands out, Deny and a question's choices
/// are outlined, and the others are quiet.
fn button(action: &WaitingAction, lang: app_core::i18n::Lang) -> Btn<'_> {
    let variant = match action {
        WaitingAction::Allow | WaitingAction::ApproveProposal => Variant::Default,
        WaitingAction::Deny
        | WaitingAction::DiscardProposal
        | WaitingAction::Choose(_)
        | WaitingAction::Review
        | WaitingAction::Continue
        | WaitingAction::ConnectProvider => Variant::Outline,
        WaitingAction::AlwaysAllow | WaitingAction::Details | WaitingAction::Reply => {
            Variant::Ghost
        }
        WaitingAction::SignIn | WaitingAction::Pay => Variant::Default,
    };
    Btn::new(action.label_in(lang))
        .variant(variant)
        .size(Size::Sm)
}

/// The row of buttons under an item's lines, `width` wide: its actions
/// in order, with Details or Reply at the row's end. Returns the one you
/// pressed.
fn buttons(
    ui: &mut Ui,
    actions: &[WaitingAction],
    width: f32,
    lang: app_core::i18n::Lang,
) -> Option<WaitingAction> {
    let mut pressed = None;
    let (lead, last) = match actions.split_last() {
        Some((last, lead)) if matches!(last, WaitingAction::Details | WaitingAction::Reply) => {
            (lead, Some(last))
        }
        _ => (actions, None),
    };
    ui.horizontal(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.x = SPACE_8;
        let mut used = 0.0;
        for action in lead {
            let shown = button(action, lang);
            used += shown.measure(ui) + SPACE_8;
            if shown.show(ui).clicked() {
                pressed = Some(action.clone());
            }
        }
        if let Some(last) = last {
            let last_button = button(last, lang);
            // The space before the last button is followed by a gap too.
            let room = (width - used - last_button.measure(ui) - SPACE_8).max(0.0);
            ui.add_space(room);
            if last_button.show(ui).clicked() {
                pressed = Some(last.clone());
            }
        }
    });
    pressed
}

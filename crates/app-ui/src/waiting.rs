//! Waiting for you, as Noura draws it wherever it shows: on Orbs Home and
//! any other plugin page that places it, and in the Inbox. Each item is a
//! card: the Orb's avatar, what it wants, the Orb, the run and when it
//! asked, then its buttons. `app-core` builds the list and answers every
//! button, so no plugin can draw or press one.

use app_core::{App, WaitingAction, WaitingItem, WaitingKind};
use egui::{Frame, Label, RichText, Stroke, Ui, UiBuilder, accesskit::Role, vec2};

use crate::{
    common::{Btn, NodeBounds, Size, Variant},
    theme::{
        BODY_SIZE, HAIRLINE, Palette, SPACE_4, SPACE_8, SPACE_12, SPACE_16, Weight, card_radius,
        font, surface_shadow,
    },
};

/// What the windows that drew Waiting for you this frame note, so a plain
/// chat's call waits in the list rather than on a sheet of its own.
#[derive(Clone, Copy, Default)]
struct Drawn(u64);

/// Note that Waiting for you drew in this window this frame.
fn note_drawn(ui: &Ui) {
    let frame = ui.ctx().cumulative_frame_nr();
    ui.ctx()
        .data_mut(|data| data.insert_temp(egui::Id::unique("waiting-drawn"), Drawn(frame)));
}

/// Whether Waiting for you drew in this window this frame or the last.
pub(crate) fn drawn(ctx: &egui::Context) -> bool {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|data| data.get_temp::<Drawn>(egui::Id::unique("waiting-drawn")))
        .is_some_and(|Drawn(drawn)| drawn + 1 >= frame)
}

/// Waiting for you: its heading with the count, then a card per item,
/// newest first. Draws nothing while nothing waits.
pub(crate) fn list(ui: &mut Ui, app: &mut App) {
    let lang = app.lang();
    let items = app.waiting();
    if items.is_empty() {
        return;
    }
    note_drawn(ui);
    let title = lang.pick("Waiting for you", "En attente", "Esperando tu respuesta");
    let count = u32::try_from(items.len()).ok();
    crate::plugin_view::section_header_with_icon(ui, title, count, None, Some(crate::icons::AI));
    let details: Vec<String> = items.iter().map(|item| app.waiting_detail(item)).collect();
    let mut pressed = None;
    let builder = UiBuilder::new()
        .accessibility_role(Role::List)
        .accessibility_label(title);
    // Every card takes the list's width, measured once, as a card's border
    // would widen the room the next one measures.
    let width = ui.available_width();
    ui.bounded_scope(builder, |ui| {
        ui.spacing_mut().item_spacing.y = SPACE_8;
        for (item, detail) in items.iter().zip(&details) {
            ui.push_id(&item.id, |ui| {
                if let Some(action) = card(ui, item, detail, width, lang) {
                    pressed = Some((item.clone(), action));
                }
            });
        }
    });
    if let Some((item, action)) = pressed {
        // A failure, as for an item answered elsewhere, shows as a notice
        // or simply lets the item go at the next frame.
        let _ = app.act_on_waiting(&item, &action);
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
                        if let WaitingKind::PluginProposal { proposal } = &item.kind {
                            ui.add_space(SPACE_4);
                            let caps = if proposal.capabilities.is_empty() {
                                lang.pick(
                                    "No extra capabilities requested.",
                                    "Aucune autorisation supplémentaire demandée.",
                                    "No se solicitaron permisos adicionales.",
                                )
                                .to_owned()
                            } else {
                                proposal
                                    .capabilities
                                    .iter()
                                    .map(|cap| format!("{} — {}", cap.name, cap.description))
                                    .collect::<Vec<_>>()
                                    .join("\n")
                            };
                            Frame::new()
                                .fill(palette.muted)
                                .corner_radius(egui::CornerRadius::same(6))
                                .inner_margin(crate::theme::margin_xy(SPACE_8, SPACE_8))
                                .show(ui, |ui| {
                                    ui.add(
                                        Label::new(
                                            RichText::new(caps)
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
        WaitingAction::Allow | WaitingAction::ApproveProposal | WaitingAction::ApprovePlugin => {
            Variant::Default
        }
        WaitingAction::Deny
        | WaitingAction::DiscardProposal
        | WaitingAction::DiscardPlugin
        | WaitingAction::Choose(_)
        | WaitingAction::Review
        | WaitingAction::Continue => Variant::Outline,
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

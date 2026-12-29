//! Waiting for you: one inline card component for approvals, reviews,
//! proposals, run limits, browser waits, and agent questions inside Chat
//! and Orbs conversations, plus the sidebar status dots (orange for action
//! required, blue for finished unread) and the legacy host list node.
//! `app-core` builds the list and answers every button, so no plugin can
//! draw or press one.

use app_core::{
    AnsweredChoice, App, ItemStatus, PluginColor, WaitingAction, WaitingItem, WaitingKind,
    WaitingScope,
};
use egui::{
    Align2, Frame, Label, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder,
    accesskit::Role, pos2, vec2,
};

use crate::{
    common::{NodeBounds, focus_ring, mix},
    presses::Presses,
    theme::{
        BODY_SIZE, HAIRLINE, Palette, SPACE_4, SPACE_8, SPACE_12, SPACE_16, SUPPORTING_SIZE,
        Weight, card_radius, control_radius, control_sm_radius, font, pill, surface_shadow,
    },
};

/// Height of one clickable option row inside an inline waiting card.
const CHOICE_ROW_HEIGHT: f32 = 34.0;
/// Diameter of the letter badge (`A`, `B`, `C`, ...) on each option row.
const LETTER_BADGE: f32 = 20.0;

/// Where this window drew Waiting for you in a frame, so that nothing it
/// lists sends a notification.
#[derive(Clone, Default)]
struct Drawn {
    frame: u64,
    scopes: Vec<WaitingScope>,
}

/// Note that Waiting for you drew with `scope` in this window this frame.
pub(crate) fn note_drawn(ui: &Ui, scope: &WaitingScope) {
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

/// The dot in Chat's and Orbs' sidebar beside `row`: orange when something
/// waits for your action (always takes priority), or blue when a turn
/// finished unread.
pub(crate) fn sidebar_mark(app: &App, page: &str, row: &str) -> Option<ItemStatus> {
    if !matches!(page, app_core::CHAT_PAGE | app_core::ORBS_PAGE) {
        return None;
    }
    let lang = app.lang();
    if app.waiting().iter().any(|item| item.waits_in(row)) {
        return Some(ItemStatus {
            label: title(lang).to_owned(),
            color: PluginColor::Orange,
        });
    }
    if app.is_unread_finished(page, row) {
        return Some(ItemStatus {
            label: lang.pick("Unread", "Non lu", "Sin leer").to_owned(),
            color: PluginColor::Blue,
        });
    }
    None
}

fn title(lang: app_core::i18n::Lang) -> &'static str {
    lang.pick("Waiting for you", "En attente", "Esperando tu respuesta")
}

/// The items that belong to `scope`, newest first.
pub(crate) fn inline_items(app: &App, scope: &WaitingScope) -> Vec<WaitingItem> {
    app.waiting()
        .into_iter()
        .filter(|item| scope.lists(item))
        .collect()
}

/// Render `items` inline inside a conversation thread, right above the
/// composer: no section heading, no count, no AI icon, and no Orb avatar.
pub(crate) fn inline_list(ui: &mut Ui, app: &mut App, items: &[WaitingItem]) {
    if items.is_empty() {
        return;
    }
    let lang = app.lang();
    let details: Vec<String> = items.iter().map(|item| inline_detail(app, item)).collect();
    let mut pressed = None;
    // The approval/review sheet covers the cards, so they settle again as it closes.
    let covered = app.approval_sheet().is_some();
    let width = ui.available_width();
    ui.spacing_mut().item_spacing.y = SPACE_8;
    let start = ui.min_rect().min.to_vec2();
    let ids: Vec<&String> = items.iter().map(|item| &item.id).collect();
    let place = ui.scope_id().with("inline-waiting-presses");
    let last = ui.data(|data| data.get_temp(place));
    let list = Presses::show(last, ui.ctx(), place.with(ids));
    ui.data_mut(|data| data.insert_temp(place, list));
    let kept = list.has_settled(ui.ctx());
    for (item, detail) in items.iter().zip(&details) {
        let shown = ui.push_id(&item.id, |ui| {
            let action = inline_card(ui, item, detail, width, lang, true);
            (ui.scope_id().with("presses"), action)
        });
        let (card_place, action) = shown.inner;
        let last = ui.data(|data| data.get_temp(card_place));
        let question = card_place.with(covered);
        let screen = shown.response.rect;
        let rect = screen.translate(-start);
        let presses = Presses::show_at(last, ui.ctx(), question, rect, screen, kept);
        ui.data_mut(|data| data.insert_temp(card_place, presses));
        if let Some(action) = action
            && presses.count()
        {
            pressed = Some((item.clone(), action));
        }
    }
    if let Some((item, action)) = pressed {
        app.answer_waiting(&item, &action);
    }
}

/// Legacy host list node for third-party plugins that explicitly place
/// `view.waiting(...)`. Renders the same unified cards under a list role.
pub(crate) fn list(ui: &mut Ui, app: &mut App, scope: &WaitingScope) {
    let lang = app.lang();
    note_drawn(ui, scope);
    let items = inline_items(app, scope);
    if items.is_empty() {
        return;
    }
    let title = title(lang);
    let count = u32::try_from(items.len()).ok();
    crate::plugin_view::section_header_with_icon(ui, title, count, None, Some(crate::icons::AI));
    let details: Vec<String> = items.iter().map(|item| app.waiting_detail(item)).collect();
    let mut pressed = None;
    let covered = app.approval_sheet().is_some();
    let builder = UiBuilder::new()
        .accessibility_role(Role::List)
        .accessibility_label(title);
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
                let action = inline_card(ui, item, detail, width, lang, false);
                (ui.scope_id().with("presses"), action)
            });
            let (card_place, action) = shown.inner;
            let last = ui.data(|data| data.get_temp(card_place));
            let question = card_place.with(covered);
            let screen = shown.response.rect;
            let rect = screen.translate(-start);
            let presses = Presses::show_at(last, ui.ctx(), question, rect, screen, kept);
            ui.data_mut(|data| data.insert_temp(card_place, presses));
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

/// Subtitle line for an inline conversation card: keeps only information
/// that adds context (`Review` pause reason and `Limit` reason), dropping
/// redundant `"Orb · Run · Now"` metadata on cards already inside that thread.
fn inline_detail(app: &App, item: &WaitingItem) -> String {
    match &item.kind {
        WaitingKind::Review { .. } | WaitingKind::Limit { .. } => app.waiting_detail(item),
        WaitingKind::Approval { .. }
        | WaitingKind::Question { .. }
        | WaitingKind::BrowserWait { .. }
        | WaitingKind::Proposal { .. } => String::new(),
    }
}

/// The actions shown inside a card, in display order. Inline conversation
/// cards omit the redundant `Reply` button on questions because the composer
/// sits right underneath, and place `Allow` ahead of `Deny`.
fn card_actions(item: &WaitingItem, inline: bool) -> Vec<WaitingAction> {
    let mut actions = item.actions();
    if inline && matches!(item.kind, WaitingKind::Question { .. }) {
        actions.retain(|action| !matches!(action, WaitingAction::Reply));
    }
    if inline
        && let (Some(allow), Some(deny)) = (
            actions
                .iter()
                .position(|a| matches!(a, WaitingAction::Allow)),
            actions
                .iter()
                .position(|a| matches!(a, WaitingAction::Deny)),
        )
        && deny < allow
    {
        actions.swap(allow, deny);
    }
    actions
}

/// One unified inline prompt card, `width` wide border included.
/// Returns the action you pressed.
fn inline_card(
    ui: &mut Ui,
    item: &WaitingItem,
    detail: &str,
    width: f32,
    lang: app_core::i18n::Lang,
    inline: bool,
) -> Option<WaitingAction> {
    let palette = Palette::of(ui.ctx());
    let line = item.line_in(lang);
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(format!("{line}, {}", item.orb.name));
    let mut pressed = None;
    let border = Stroke::new(HAIRLINE, palette.border);
    let dark = ui.visuals().dark_mode;
    let actions = card_actions(item, inline);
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
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = SPACE_4;
                    ui.add(
                        Label::new(
                            RichText::new(&line)
                                .font(font(ui.ctx(), BODY_SIZE, Weight::Semibold))
                                .color(palette.foreground),
                        )
                        .wrap(),
                    );
                    if !detail.trim().is_empty() {
                        crate::common::muted(ui, detail);
                    }
                    if let WaitingKind::Review {
                        changes,
                        key_unavailable: false,
                        ..
                    } = &item.kind
                        && !changes.is_empty()
                    {
                        ui.add_space(SPACE_4);
                        review_changes(ui, changes, inner, lang);
                    }
                    if let WaitingKind::Proposal { proposal } = &item.kind {
                        ui.add_space(SPACE_4);
                        Frame::new()
                            .fill(palette.muted)
                            .corner_radius(control_sm_radius())
                            .inner_margin(crate::theme::margin_xy(SPACE_8, SPACE_8))
                            .show(ui, |ui| {
                                ui.set_width((inner - 2.0 * SPACE_8).max(0.0));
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
                    if let [only] = actions.as_slice() {
                        ui.add_space(SPACE_8);
                        if crate::common::Btn::new(only.label_in(lang))
                            .show(ui)
                            .clicked()
                        {
                            pressed = Some(only.clone());
                        }
                    } else if actions.len() >= 2 {
                        ui.add_space(SPACE_8);
                        ui.spacing_mut().item_spacing.y = SPACE_4;
                        for (index, action) in actions.iter().enumerate() {
                            if choice_row(ui, index, action.label_in(lang), inner, &palette) {
                                pressed = Some(action.clone());
                            }
                        }
                    }
                });
            });
    });
    pressed
}

/// One settled, non-interactive card for a past `ask` question whose reply
/// matched a preset choice: muted question text on top and the single chosen
/// option with its original letter pill highlighted in the brand accent.
pub(crate) fn answered_choice_card(ui: &mut Ui, answered: &AnsweredChoice, width: f32) {
    let palette = Palette::of(ui.ctx());
    let border = Stroke::new(HAIRLINE, palette.border);
    let dark = ui.visuals().dark_mode;
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(format!("{}: {}", answered.question, answered.choice_label));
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
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = SPACE_8;
                    ui.add(
                        Label::new(
                            RichText::new(&answered.question)
                                .font(font(ui.ctx(), BODY_SIZE, Weight::Medium))
                                .color(palette.muted_foreground),
                        )
                        .wrap(),
                    );
                    let _ = paint_choice_row(
                        ui,
                        answered.choice_index,
                        &answered.choice_label,
                        inner,
                        &palette,
                        false,
                        true,
                    );
                });
            });
    });
}

/// Compact capability additions/removals shown directly inside an inline
/// Orb permission card.
fn review_changes(
    ui: &mut Ui,
    changes: &[app_core::grants::CapabilityChange],
    width: f32,
    lang: app_core::i18n::Lang,
) {
    let palette = Palette::of(ui.ctx());
    let builder = UiBuilder::new()
        .accessibility_role(Role::List)
        .accessibility_label(lang.pick("Changes", "Modifications", "Cambios"));
    ui.bounded_scope(builder, |ui| {
        Frame::new()
            .fill(palette.muted)
            .corner_radius(control_sm_radius())
            .inner_margin(crate::theme::margin_xy(SPACE_12, SPACE_8))
            .show(ui, |ui| {
                let inner = (width - 2.0 * SPACE_12).max(0.0);
                ui.set_width(inner);
                egui::ScrollArea::vertical()
                    .id_salt("inline-review-changes")
                    .max_height(140.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = SPACE_4;
                        for change in changes {
                            review_change_row(ui, change, inner, lang);
                        }
                    });
            });
    });
}

fn review_change_row(
    ui: &mut Ui,
    change: &app_core::grants::CapabilityChange,
    width: f32,
    lang: app_core::i18n::Lang,
) {
    let palette = Palette::of(ui.ctx());
    let spoken = if change.added {
        change.words.clone()
    } else {
        let words = &change.words;
        match lang {
            app_core::i18n::Lang::En => format!("Remove: {words}"),
            app_core::i18n::Lang::Fr => format!("Retirer : {words}"),
            app_core::i18n::Lang::Es => format!("Quitar: {words}"),
        }
    };
    let sign_room = 18.0;
    let text_room = (width - sign_room).max(0.0);
    let galley = ui.painter().layout(
        change.words.clone(),
        font(ui.ctx(), BODY_SIZE, Weight::Regular),
        palette.foreground,
        text_room,
    );
    let height = galley.size().y.max(20.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(Role::ListItem, true, spoken.as_str()));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let sign = Rect::from_center_size(
            pos2(rect.left() + 6.0, rect.top() + height / 2.0),
            vec2(10.0, 10.0),
        );
        let mid = sign.center();
        let stroke = Stroke::new(1.3, palette.muted_foreground);
        painter.line_segment(
            [pos2(sign.left(), mid.y), pos2(sign.right(), mid.y)],
            stroke,
        );
        if change.added {
            painter.line_segment(
                [pos2(mid.x, sign.top()), pos2(mid.x, sign.bottom())],
                stroke,
            );
        }
        painter.galley(
            pos2(
                rect.left() + sign_room,
                rect.top() + (height - galley.size().y) / 2.0,
            ),
            galley,
            palette.foreground,
        );
    }
}

/// One stacked choice row: a subtle circular letter badge (`A`, `B`, ...)
/// and the plain action label. AccessKit sees a single button labeled with
/// `label` when `interactive`.
fn choice_row(ui: &mut Ui, index: usize, label: &str, width: f32, palette: &Palette) -> bool {
    paint_choice_row(ui, index, label, width, palette, true, false)
}

fn paint_choice_row(
    ui: &mut Ui,
    index: usize,
    label: &str,
    width: f32,
    palette: &Palette,
    interactive: bool,
    accent: bool,
) -> bool {
    let letter = char::from_u32(u32::from(b'A') + u32::try_from(index % 26).unwrap_or(0))
        .unwrap_or('A')
        .to_string();
    let sense = if interactive {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, CHOICE_ROW_HEIGHT), sense);
    if interactive {
        response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, label));
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let corner = control_radius();
        let pressed = interactive && response.is_pointer_button_down_on();
        let hovered = interactive && response.hovered();
        if pressed {
            painter.rect_filled(
                rect,
                corner,
                mix(palette.control_hover, palette.foreground, 0.06),
            );
        } else if hovered {
            painter.rect_filled(rect, corner, palette.control_hover);
        }
        if interactive && response.has_focus() {
            focus_ring(painter, rect, corner, palette);
        }
        let badge_rect = Rect::from_center_size(
            pos2(rect.left() + SPACE_8 + LETTER_BADGE / 2.0, rect.center().y),
            vec2(LETTER_BADGE, LETTER_BADGE),
        );
        let (badge_fill, badge_stroke, badge_ink) = if accent {
            (
                palette.brand,
                Stroke::NONE,
                crate::theme::contrast_ink(palette.brand),
            )
        } else {
            let fill = if hovered || pressed {
                mix(palette.muted, palette.foreground, 0.08)
            } else {
                palette.muted
            };
            (
                fill,
                Stroke::new(HAIRLINE, palette.border),
                palette.muted_foreground,
            )
        };
        painter.rect(
            badge_rect,
            pill(),
            badge_fill,
            badge_stroke,
            StrokeKind::Inside,
        );
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            letter,
            font(ui.ctx(), SUPPORTING_SIZE - 1.0, Weight::Medium),
            badge_ink,
        );
        let text_left = badge_rect.right() + SPACE_12;
        let text_room = (rect.right() - text_left - SPACE_8).max(0.0);
        let galley = painter.layout(
            label.to_owned(),
            font(ui.ctx(), BODY_SIZE, Weight::Medium),
            palette.foreground,
            text_room,
        );
        painter.galley(
            pos2(text_left, rect.center().y - galley.size().y / 2.0),
            galley,
            palette.foreground,
        );
    }
    interactive && response.clicked()
}

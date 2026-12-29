//! The share dialog (sync-v2.md §24): the expiry of a new link, Create
//! link, the note's links from this computer with Copy, Update and Revoke,
//! and every active link of the workspace with Revoke. The dialog only
//! draws what `app-core` reports and sends back what you do.

use app_core::App;
use app_core::shares::{
    DEFAULT_SHARE_DAYS, Digest, NoteLinkEntry, ShareAction, WorkspaceLinkEntry,
};
use egui::{
    Align, Frame, Id, Key, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui, UiBuilder,
    accesskit::Role, pos2, vec2,
};

use crate::common::{
    self, Btn, NodeBounds, Size, Variant, callout_frame, description, dialog_footer, dialog_title,
    field_label, muted, section_card,
};
use crate::theme::{
    HAIRLINE, Palette, ROW_HEIGHT, SPACE_0, SPACE_4, SPACE_8, SPACE_12, SUPPORTING_SIZE, margin_xy,
    spacing,
};

/// Draws the share dialog while it's open, and copies a new link once.
pub(crate) fn dialog(ui: &mut Ui, app: &mut App) {
    let lang = app.lang();
    let screen = app.share_screen();
    let confirm_id = ui.make_persistent_id("share-revoke-confirm");
    if !screen.open {
        ui.data_mut(|data| data.remove::<Digest>(confirm_id));
        return;
    }
    if let Some(link) = &screen.copy {
        ui.ctx().copy_text(link.0.to_string());
        app.share_action(ShareAction::Copied);
    }
    let palette = Palette::of(ui.ctx());
    let mut actions = Vec::new();
    let prev_confirm = ui.data(|data| data.get_temp::<Digest>(confirm_id));
    let mut confirm_revoke = prev_confirm;
    let modal = common::dialog(ui.ctx(), Id::unique("share-link")).show(ui.ctx(), |ui| {
        ui.set_width(420.0);
        ui.spacing_mut().item_spacing.y = SPACE_8;
        dialog_title(ui, &app_core::format_in!(lang, "Share \u{201c}{}\u{201d}", "Partager « {0} »", "Compartir «{0}»", screen.note));
        if let Some(why) = &screen.unavailable {
            description(ui, &lang.message(why));
            let pressed = dialog_footer(ui, vec![Btn::new(lang.pick("Done", "Terminé", "Listo")).variant(Variant::Default)]);
            if pressed[0].clicked() {
                actions.push(ShareAction::Close);
            }
            return;
        }
        description(
            ui,
            lang.pick("Anyone with the link can read this snapshot without an account. Images aren\u{2019}t shared.", "Toute personne ayant le lien peut lire cette version sans compte. Les images ne sont pas partagées.", "Cualquiera con el enlace puede leer esta versión sin una cuenta. Las imágenes no se comparten."),
        );
        ui.add_space(SPACE_8);
        let mut days = screen.days.clamp(1, DEFAULT_SHARE_DAYS);
        field_label(ui, &expiry_label(days, lang));
        if expiry_slider(ui, &mut days) {
            actions.push(ShareAction::SetDays(days));
        }
        ui.add_space(SPACE_8);
        if Btn::new(lang.pick("Copy link", "Copier le lien", "Copiar enlace"))
            .variant(Variant::Default)
            .enabled(!screen.busy)
            .show(ui)
            .clicked()
        {
            actions.push(ShareAction::Create);
        }
        if let Some(notice) = &screen.notice {
            callout_frame(ui.ctx()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                crate::common::message_label(ui, notice);
            });
        }
        if let Some(problem) = &screen.problem {
            crate::settings::alert_box(ui, problem);
        }
        if !screen.links.is_empty() {
            ui.add_space(SPACE_8);
            field_label(ui, lang.pick("This note\u{2019}s links", "Liens de cette note", "Enlaces de esta nota"));
            section_card(ui.ctx()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = SPACE_0;
                for (index, link) in screen.links.iter().enumerate() {
                    if index > 0 {
                        let y = ui.cursor().top();
                        ui.painter().hline(
                            ui.max_rect().x_range(),
                            y,
                            Stroke::new(HAIRLINE, palette.border),
                        );
                    }
                    Frame::new()
                        .inner_margin(margin_xy(SPACE_12, SPACE_8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if let Some(action) = note_link_row(ui, link, !screen.busy) {
                                match action {
                                    LinkAction::Copy => {
                                        actions.push(ShareAction::Copy(link.token_hash));
                                    }
                                    LinkAction::Update => {
                                        actions.push(ShareAction::Update(link.token_hash));
                                    }
                                    LinkAction::Revoke => confirm_revoke = Some(link.token_hash),
                                }
                            }
                        });
                }
            });
        }
        if !screen.workspace_links.is_empty() {
            ui.add_space(SPACE_8);
            field_label(ui, lang.pick("All links in this workspace", "Tous les liens de cet espace", "Todos los enlaces de este espacio"));
            section_card(ui.ctx()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = SPACE_0;
                for (index, link) in screen.workspace_links.iter().enumerate() {
                    if index > 0 {
                        let y = ui.cursor().top();
                        ui.painter().hline(
                            ui.max_rect().x_range(),
                            y,
                            Stroke::new(HAIRLINE, palette.border),
                        );
                    }
                    Frame::new()
                        .inner_margin(margin_xy(SPACE_12, SPACE_8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if workspace_link_row(ui, link, !screen.busy) {
                                confirm_revoke = Some(link.token_hash);
                            }
                        });
                }
            });
        }
        let pressed = dialog_footer(ui, vec![Btn::new(lang.pick("Done", "Terminé", "Listo"))]);
        if pressed[0].clicked() {
            actions.push(ShareAction::Close);
        }
    });
    if let Some(hash) = confirm_revoke {
        let confirm = common::dialog(ui.ctx(), Id::unique("share-revoke")).show(ui.ctx(), |ui| {
            let builder = UiBuilder::new()
                .accessibility_role(Role::Dialog)
                .accessibility_label(lang.pick(
                    "Revoke link",
                    "Révoquer le lien",
                    "Revocar enlace",
                ));
            ui.bounded_scope(builder, |ui| {
                ui.set_width(380.0);
                dialog_title(
                    ui,
                    lang.pick("Revoke link?", "Révoquer le lien ?", "¿Revocar el enlace?"),
                );
                description(
                    ui,
                    lang.pick(
                        "Anyone with the link can no longer read the note.",
                        "Les personnes ayant le lien ne pourront plus lire la note.",
                        "Quienes tengan el enlace ya no podrán leer la nota.",
                    ),
                );
                let pressed = dialog_footer(
                    ui,
                    vec![
                        Btn::new(lang.pick("Cancel", "Annuler", "Cancelar")),
                        Btn::new(lang.pick("Revoke", "Révoquer", "Revocar"))
                            .variant(Variant::Destructive),
                    ],
                );
                if prev_confirm.is_none() {
                    pressed[0].request_focus();
                }
                if pressed[1].clicked() {
                    actions.push(ShareAction::Revoke(hash));
                    confirm_revoke = None;
                }
                if pressed[0].clicked() {
                    confirm_revoke = None;
                }
            });
        });
        // Escape closes this question, not the share dialog under it.
        crate::escape::keep(ui.ctx(), confirm.response.layer_id);
        if confirm.should_close() {
            confirm_revoke = None;
        }
    }
    if crate::common::clicked_outside(&modal)
        && confirm_revoke.is_none()
        && !actions.contains(&ShareAction::Close)
    {
        actions.push(ShareAction::Close);
    }
    ui.data_mut(|data| match confirm_revoke {
        Some(hash) => {
            data.insert_temp(confirm_id, hash);
        }
        None => {
            data.remove::<Digest>(confirm_id);
        }
    });
    for action in actions {
        app.share_action(action);
    }
}

enum LinkAction {
    Copy,
    Update,
    Revoke,
}

/// The expiry in words: one day or several.
fn expiry_label(days: u8, lang: app_core::i18n::Lang) -> String {
    if days == 1 {
        lang.pick("Expires in 1 day", "Expire dans 1 jour", "Caduca en 1 día")
            .to_owned()
    } else {
        app_core::format_in!(
            lang,
            "Expires in {days} days",
            "Expire dans {days} jours",
            "Caduca en {days} días"
        )
    }
}

/// A styled day slider for the link's expiry, from 1 to 30 days. Returns
/// whether you picked another day this frame.
fn expiry_slider(ui: &mut Ui, days: &mut u8) -> bool {
    let lang = crate::common::lang(ui.ctx());
    let palette = Palette::of(ui.ctx());
    let id = ui.make_persistent_id("share-link-days");
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), ROW_HEIGHT),
        Sense::click_and_drag(),
    );
    let enabled = ui.is_enabled();
    let thumb = 16.0;
    let track = Rect::from_min_max(
        pos2(rect.left() + thumb / 2.0, rect.center().y - HAIRLINE * 2.0),
        pos2(rect.right() - thumb / 2.0, rect.center().y + HAIRLINE * 2.0),
    );
    let min = 1.0_f64;
    let max = f64::from(DEFAULT_SHARE_DAYS);
    let along = |value: f64| -> f32 {
        let t = ((value - min) / (max - min)).clamp(0.0, 1.0) as f32;
        track.left() + track.width() * t
    };
    let value_from_pointer = |pointer: Pos2| -> u8 {
        let t = ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0);
        (min + f64::from(t) * (max - min)).round() as u8
    };
    let old = *days;
    if enabled
        && let Some(pointer) = response.interact_pointer_pos()
        && (response.is_pointer_button_down_on() || response.clicked() || response.dragged())
    {
        *days = value_from_pointer(pointer).clamp(1, DEFAULT_SHARE_DAYS);
    }
    if enabled && response.has_focus() {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
        });
        ui.input(|input| {
            let mut step = 0i32;
            if input.key_pressed(Key::ArrowLeft) {
                step -= 1;
            }
            if input.key_pressed(Key::ArrowRight) {
                step += 1;
            }
            if input.key_pressed(Key::Home) {
                *days = 1;
            } else if input.key_pressed(Key::End) {
                *days = DEFAULT_SHARE_DAYS;
            } else if step != 0 {
                let moved = i16::from(*days) + step as i16;
                *days = moved.clamp(1, i16::from(DEFAULT_SHARE_DAYS)) as u8;
            }
        });
        ui.input(|input| {
            let requested = input
                .accesskit_action_requests(id, egui::accesskit::Action::SetValue)
                .filter_map(|request| match request.data {
                    Some(egui::accesskit::ActionData::NumericValue(value)) => Some(value),
                    _ => None,
                })
                .last();
            if let Some(requested) = requested {
                *days = requested.round().clamp(min, max) as u8;
            }
            let steps = input.num_accesskit_action_requests(id, egui::accesskit::Action::Increment)
                as i16
                - input.num_accesskit_action_requests(id, egui::accesskit::Action::Decrement)
                    as i16;
            if steps != 0 {
                let moved = i16::from(*days) + steps;
                *days = moved.clamp(1, i16::from(DEFAULT_SHARE_DAYS)) as u8;
            }
        });
    }
    let value_after = f64::from(*days);
    let enabled = enabled && ui.is_enabled();
    response.widget_info(|| {
        egui::WidgetInfo::slider(
            enabled,
            value_after,
            lang.pick("Link expiry", "Expiration du lien", "Caducidad del enlace"),
        )
    });
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_min_numeric_value(min);
        node.set_max_numeric_value(max);
        node.set_numeric_value_step(1.0);
        node.set_numeric_value(value_after);
        node.add_action(egui::accesskit::Action::SetValue);
        if *days < DEFAULT_SHARE_DAYS {
            node.add_action(egui::accesskit::Action::Increment);
        }
        if *days > 1 {
            node.add_action(egui::accesskit::Action::Decrement);
        }
    });
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let dark = ui.visuals().dark_mode;
        painter.rect_filled(track, crate::theme::pill(), palette.input);
        let x = along(value_after);
        let filled = Rect::from_min_max(track.min, pos2(x, track.max.y));
        painter.rect_filled(filled, crate::theme::pill(), palette.brand);
        let center = pos2(x, rect.center().y);
        let radius = if response.is_pointer_button_down_on() {
            thumb / 2.0 - 0.5
        } else {
            thumb / 2.0
        };
        let circle = Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0));
        painter.circle_filled(
            center + vec2(0.0, 1.0),
            radius,
            egui::Color32::from_black_alpha(if dark { 64 } else { 28 }),
        );
        painter.circle_filled(center, radius, egui::Color32::WHITE);
        painter.circle_stroke(center, radius, Stroke::new(HAIRLINE, palette.border));
        if response.has_focus() {
            common::focus_ring(painter, circle, crate::theme::pill(), &palette);
        }
    }
    *days != old
}

/// The note's own link: when it expires and where it was made, with its
/// actions at the end.
fn note_link_row(ui: &mut Ui, link: &NoteLinkEntry, idle: bool) -> Option<LinkAction> {
    let lang = crate::common::lang(ui.ctx());
    let mut action = None;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = spacing(ui.ctx()).gap_tight;
            let expires = ui.label(app_core::format_in!(
                lang,
                "Expires {}",
                "Expire le {0}",
                "Caduca el {0}",
                link.expires
            ));
            let version = app_core::format_in!(
                lang,
                "Version {}",
                "Version {0}",
                "Versión {0}",
                link.revision
            );
            ui.ctx().accesskit_node_builder(expires.id, |node| {
                node.set_description(version);
            });
            muted(
                ui,
                lang.pick(
                    "Created on this computer",
                    "Créé sur cet ordinateur",
                    "Creado en este equipo",
                ),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = SPACE_4;
            if Btn::new(lang.pick("Revoke", "Révoquer", "Revocar"))
                .variant(Variant::Destructive)
                .size(Size::Sm)
                .enabled(idle)
                .show(ui)
                .clicked()
            {
                action = Some(LinkAction::Revoke);
            }
            if Btn::new(lang.pick("Update", "Mettre à jour", "Actualizar"))
                .size(Size::Sm)
                .enabled(idle)
                .show(ui)
                .clicked()
            {
                action = Some(LinkAction::Update);
            }
            if Btn::new(lang.pick("Copy", "Copier", "Copiar"))
                .size(Size::Sm)
                .enabled(idle)
                .show(ui)
                .clicked()
            {
                action = Some(LinkAction::Copy);
            }
        });
    });
    action
}

/// One of the workspace's active links, with only what a person needs and
/// Revoke at the end. Returns whether you pressed Revoke.
fn workspace_link_row(ui: &mut Ui, link: &WorkspaceLinkEntry, idle: bool) -> bool {
    let lang = crate::common::lang(ui.ctx());
    let palette = Palette::of(ui.ctx());
    let mut revoke = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = spacing(ui.ctx()).gap_tight;
            let expires = ui.label(app_core::format_in!(
                lang,
                "Expires {}",
                "Expire le {0}",
                "Caduca el {0}",
                link.expires
            ));
            let detail = lang.message(&link.label).into_owned();
            ui.ctx().accesskit_node_builder(expires.id, |node| {
                node.set_description(detail);
            });
            let made = if link.own {
                lang.pick(
                    "Created on this computer",
                    "Créé sur cet ordinateur",
                    "Creado en este equipo",
                )
            } else {
                lang.pick(
                    "Created on another device",
                    "Créé sur un autre appareil",
                    "Creado en otro dispositivo",
                )
            };
            let response = if link.creator_removed {
                ui.label(
                    RichText::new(made)
                        .size(SUPPORTING_SIZE)
                        .color(palette.destructive),
                )
            } else {
                muted(ui, made)
            };
            if link.creator_removed {
                response.on_hover_text(lang.pick(
                    "Its device left the workspace.",
                    "Son appareil a quitté l'espace.",
                    "Su dispositivo salió del espacio.",
                ));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if Btn::new(lang.pick("Revoke", "Révoquer", "Revocar"))
                .variant(Variant::Destructive)
                .size(Size::Sm)
                .enabled(idle)
                .show(ui)
                .clicked()
            {
                revoke = true;
            }
        });
    });
    revoke
}

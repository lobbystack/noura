//! The location chip (ticket 15): where a run runs, another device, Noura
//! Cloud or a runner, `Moving…` while it moves, and the menu of places it
//! opens. The chip on a run and the chip on the composer are kernel host
//! nodes, drawn here from `app-core` state, so a plugin can place them but
//! never fake them or send a move.

use app_core::{App, MoveMenu, PlaceUnavailable};

use crate::{
    common::{Btn, Size, Variant, focus_ring, menu_item, menu_separator, mix, paint_spinner},
    theme::{
        BODY_SIZE, Palette, ROW_HEIGHT, SPACE_4, SPACE_6, SPACE_8, SPACE_12, Weight,
        control_sm_radius, font, margin_xy, popover_frame,
    },
};

/// The chip on the run `run`'s bar. Returns whether its menu is open.
pub(crate) fn run_chip(ui: &mut egui::Ui, app: &mut App, run: &str) -> bool {
    let Some(menu) = app.run_move_menu(run) else {
        return false;
    };
    // Its words line up with the text over and under it, so the room around
    // them, which only shows on hover, starts before it.
    let inset = if menu.moving() {
        SPACE_8
    } else {
        Size::Sm.padding().0
    };
    let row = ui.available_rect_before_wrap();
    let builder = egui::UiBuilder::new()
        .id_salt(("run-location", run))
        .max_rect(egui::Rect::from_min_max(
            row.min - egui::vec2(inset, 0.0),
            row.max,
        ))
        .layout(*ui.layout());
    let mut chip = ui.new_child(builder);
    let opened = draw(&mut chip, app, &menu, Some(run), false);
    // Only what's inside the row counts, so nothing after it moves too.
    ui.advance_cursor_after_rect(chip.min_rect().intersect(row));
    opened
}

/// The chip on Home's composer. Returns whether its menu is open.
pub(crate) fn composer_chip(ui: &mut egui::Ui, app: &mut App, id: &str) -> bool {
    let menu = app.composer_move_menu();
    ui.push_id(id, |ui| draw(ui, app, &menu, None, true)).inner
}

/// A ghost chip button showing an animated spinner before `text`.
fn moving_chip(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let palette = Palette::of(ui.ctx());
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        font(ui.ctx(), BODY_SIZE, Weight::Medium),
        egui::Color32::PLACEHOLDER,
    );
    let lead = SPACE_8 + 16.0 + SPACE_4;
    let width = lead + galley.size().x + SPACE_12;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let pressed = response.is_pointer_button_down_on();
        let hovered = response.hovered();
        let fill = if pressed {
            mix(palette.accent, palette.foreground, 0.05)
        } else if hovered {
            palette.accent
        } else {
            egui::Color32::TRANSPARENT
        };
        let paint_rect = if pressed { rect.shrink(0.5) } else { rect };
        ui.painter()
            .rect_filled(paint_rect, control_sm_radius(), fill);
        if response.has_focus() {
            focus_ring(ui.painter(), paint_rect, control_sm_radius(), &palette);
        }
        let spinner_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + SPACE_8 + 8.0, rect.center().y),
            egui::vec2(16.0, 16.0),
        );
        paint_spinner(ui, spinner_rect, palette.foreground);
        let at = egui::pos2(rect.left() + lead, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, palette.foreground);
    }
    response
}

fn draw(
    ui: &mut egui::Ui,
    app: &mut App,
    menu: &MoveMenu,
    run: Option<&str>,
    composer: bool,
) -> bool {
    let lang = app.lang();
    let platform = app.platform();
    let chip = menu.chip(platform, lang);
    let moving = menu.moving();
    let response = if moving {
        moving_chip(ui, &chip)
    } else {
        Btn::new(&chip)
            .variant(Variant::Ghost)
            .size(Size::Sm)
            .show(ui)
    };
    let name = if menu.works_elsewhere {
        chip.clone()
    } else if composer {
        lang.pick("Run on", "Exécuter sur", "Ejecutar en")
            .to_owned()
    } else {
        app_core::format_in!(
            lang,
            "Run on: {chip}",
            "Exécuter sur : {chip}",
            "Ejecutar en: {chip}"
        )
    };
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_label(&name);
        if composer {
            node.set_role(egui::accesskit::Role::ComboBox);
            node.set_value(chip.clone());
        } else {
            node.set_role(egui::accesskit::Role::Button);
        }
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
    });
    let open_key = response.id.with("location-open");
    let open = ui
        .ctx()
        .data(|data| data.get_temp::<bool>(open_key))
        .unwrap_or(false);
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_expanded(open));
    let popup = egui::Popup::menu(&response)
        .frame(popover_frame(ui.ctx()))
        .align(egui::RectAlign::BOTTOM_END)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .gap(SPACE_4);
    let mut opened = false;
    let mut chosen: Option<String> = None;
    let mut cancel = false;
    let mut confirm = false;
    let mut see_plans = false;
    popup.show(|ui| {
        opened = true;
        ui.set_min_width(240.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        if let Some(stuck) = &menu.stuck {
            for place in &menu.places {
                let detail = place.unavailable.map(|reason| reason.label_in(lang));
                let item = menu_item(
                    ui,
                    None,
                    &place.name,
                    detail,
                    place.current,
                    place.unavailable == Some(PlaceUnavailable::NeedsPlan),
                );
                if item.clicked() && place.unavailable == Some(PlaceUnavailable::NeedsPlan) {
                    see_plans = true;
                }
            }
            menu_separator(ui);
            egui::Frame::new()
                .inner_margin(margin_xy(SPACE_8, SPACE_4))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(lang.message(stuck))
                            .size(BODY_SIZE)
                            .color(Palette::of(ui.ctx()).muted_foreground),
                    );
                });
            return;
        }
        if let Some(line) = &menu.confirm {
            egui::Frame::new()
                .inner_margin(margin_xy(SPACE_8, SPACE_6)) // half-step: popover confirmation inset
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = SPACE_8;
                    ui.label(
                        egui::RichText::new(lang.message(line))
                            .size(BODY_SIZE)
                            .color(Palette::of(ui.ctx()).foreground),
                    );
                    ui.horizontal(|ui| {
                        if Btn::new(lang.pick("Cancel", "Annuler", "Cancelar"))
                            .size(Size::Sm)
                            .show(ui)
                            .clicked()
                        {
                            cancel = true;
                            ui.close();
                        }
                        if Btn::new(lang.pick("Move", "Déplacer", "Mover"))
                            .variant(Variant::Default)
                            .size(Size::Sm)
                            .show(ui)
                            .clicked()
                        {
                            confirm = true;
                            ui.close();
                        }
                    });
                });
            return;
        }
        for place in &menu.places {
            let detail = place.unavailable.map(|reason| reason.label_in(lang));
            let enabled = match place.unavailable {
                Some(PlaceUnavailable::NeedsPlan) => true,
                Some(_) => false,
                None => true,
            };
            let item = menu_item(ui, None, &place.name, detail, place.current, enabled);
            if item.clicked() {
                if place.unavailable == Some(PlaceUnavailable::NeedsPlan) {
                    see_plans = true;
                    ui.close();
                } else {
                    chosen = Some(place.location.id());
                    if run.is_none() {
                        ui.close();
                    }
                }
            }
        }
    });
    ui.ctx().data_mut(|data| data.insert_temp(open_key, opened));
    if see_plans {
        app.open_settings_at(app_core::settings_section::SYNC_ACCOUNT);
    }
    if let Some(place) = chosen {
        let popup_id = response.id.with("popup");
        if let Some(run) = run {
            // A failed move leaves the menu as it was; the next frame shows
            // the record's place. A move that leaves something behind keeps
            // the menu open, now asking to confirm.
            let picked = app.pick_run_place(run, &place);
            let asking = picked.is_ok()
                && app
                    .run_move_menu(run)
                    .is_some_and(|menu| menu.confirm.is_some());
            if !asking {
                egui::Popup::close_id(ui.ctx(), popup_id);
            }
        } else {
            let _ = app.pick_composer_place(&place);
            egui::Popup::close_id(ui.ctx(), popup_id);
        }
        ui.ctx().request_repaint();
    }
    if let Some(run) = run {
        if cancel {
            app.cancel_run_move(run);
            ui.ctx().request_repaint();
        }
        if confirm {
            let _ = app.confirm_run_move(run);
            ui.ctx().request_repaint();
        }
    }
    open || opened
}

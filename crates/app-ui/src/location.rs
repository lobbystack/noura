//! The location chip (ticket 15): where a run runs, another device, Noura
//! Cloud or a runner, `Moving…` while it moves, and the menu of places it
//! opens. The chip on a run and the chip on the composer are kernel host
//! nodes, drawn here from `app-core` state, so a plugin can place them but
//! never fake them or send a move.

use app_core::{App, MoveMenu, PlaceUnavailable};

use crate::{
    common::{Btn, Size, Variant, menu_item, menu_separator},
    theme::SPACE_4,
};

/// The chip on the run `run`'s bar.
pub(crate) fn run_chip(ui: &mut egui::Ui, app: &mut App, run: &str) {
    let Some(menu) = app.run_move_menu(run) else {
        return;
    };
    ui.push_id(("run-location", run), |ui| {
        draw(ui, app, &menu, Some(run), false);
    });
}

/// The chip on Home's composer.
pub(crate) fn composer_chip(ui: &mut egui::Ui, app: &mut App, id: &str) {
    let menu = app.composer_move_menu();
    ui.push_id(id, |ui| {
        draw(ui, app, &menu, None, true);
    });
}

fn draw(ui: &mut egui::Ui, app: &mut App, menu: &MoveMenu, run: Option<&str>, composer: bool) {
    let platform = app.platform();
    let chip = menu.chip(platform);
    let moving = menu.moving();
    let mut button = Btn::new(&chip).variant(Variant::Ghost).size(Size::Sm);
    if moving {
        button = button.icon(crate::icons::SPINNER);
    }
    let response = button.show(ui);
    let name = if composer {
        "Where it runs".to_owned()
    } else {
        format!("Where it runs: {chip}")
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
    let open = ui
        .ctx()
        .data(|data| data.get_temp::<bool>(egui::Id::unique(("location-open", &name))))
        .unwrap_or(false);
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_expanded(open));
    let popup = egui::Popup::menu(&response)
        .frame(crate::common::menu_frame(ui.ctx()))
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
                let detail = place.unavailable.map(|reason| reason.label());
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
            ui.add_space(SPACE_4);
            ui.label(
                egui::RichText::new(stuck)
                    .size(crate::theme::BODY_SIZE)
                    .color(crate::theme::Palette::of(ui.ctx()).muted_foreground),
            );
            return;
        }
        if let Some(line) = &menu.confirm {
            ui.add_space(SPACE_4);
            ui.label(
                egui::RichText::new(line)
                    .size(crate::theme::BODY_SIZE)
                    .color(crate::theme::Palette::of(ui.ctx()).foreground),
            );
            ui.add_space(SPACE_4);
            ui.horizontal(|ui| {
                if Btn::new("Cancel").size(Size::Sm).show(ui).clicked() {
                    cancel = true;
                    ui.close();
                }
                if Btn::new("Move")
                    .variant(Variant::Default)
                    .size(Size::Sm)
                    .show(ui)
                    .clicked()
                {
                    confirm = true;
                    ui.close();
                }
            });
            return;
        }
        for place in &menu.places {
            let detail = place.unavailable.map(|reason| reason.label());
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
    ui.ctx()
        .data_mut(|data| data.insert_temp(egui::Id::unique(("location-open", &name)), opened));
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
}

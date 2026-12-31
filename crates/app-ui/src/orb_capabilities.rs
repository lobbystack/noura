//! The part of an Orb's panel that widens what it may do: Runs on, Access,
//! the MCP servers it may use and its routines (ADR 0009, as changed on
//! 2026-12-13).
//! The AI plugin places it and Noura draws it and answers it, so no
//! plugin can change these. A change here signs a new grant in the same
//! step, with no screen of its own. The default Orb shows Access alone.

use app_core::{App, CapabilityChoice, OrbCapabilities, OrbRoutine, i18n::Lang};
use egui::{
    Layout, Rect, RichText, Sense, Stroke, Ui, UiBuilder, WidgetInfo,
    accesskit::{HasPopup, Role},
    pos2, vec2,
};

use crate::{
    ai::alert,
    common::{self, Btn, NodeBounds, Size, Variant},
    icons,
    plugin_view::access,
    theme::{
        BODY_SIZE, HAIRLINE, ICON_SMALL, ICON_XS, Palette, SPACE_4, SPACE_8, SPACE_12, SPACE_16,
        SUPPORTING_SIZE, Weight, control_sm_radius, font, margin_xy, spacing,
    },
};

/// The height of a setting's line, as the panel's other settings have.
const LINE: f32 = 28.0;

/// The controls for the Orb `orb` (Settings sub-view): Runs on, Access, and
/// Connected tools.
pub(crate) fn controls(ui: &mut Ui, app: &mut App, orb: &str) {
    let lang = app.lang();
    let problem_id = egui::Id::unique(("orb-capabilities-problem", orb));
    let shown = match app.orb_capabilities(orb) {
        Ok(shown) => shown,
        Err(error) => {
            alert(ui, &error.message);
            return;
        }
    };
    let builder = UiBuilder::new().accessibility_role(Role::Group);
    let choice = ui
        .bounded_scope(builder, |ui| {
            let mut choice = None;
            let mut drew_row = false;
            ui.spacing_mut().item_spacing.y = SPACE_8;
            let problem: Option<String> = ui.data(|data| data.get_temp(problem_id));
            if let Some(problem) = problem {
                alert(ui, &problem);
            }
            if !shown.runs_on.is_empty() {
                choice = choice.or(runs_on(ui, &shown));
                drew_row = true;
            }
            if drew_row {
                divider(ui);
            }
            choice = choice.or(access_line(ui, &shown));
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            {
                divider(ui);
                let mut browser = shown.browser;
                if switch_line(
                    ui,
                    lang.pick("Browser", "Navigateur", "Navegador"),
                    &mut browser,
                ) {
                    choice = Some(CapabilityChoice::Browser(browser));
                }
            }
            if !shown.connectors.is_empty() {
                divider(ui);
                common::muted(ui, crate::connected_tools::short_heading(lang));
            }
            for connector in &shown.connectors {
                let mut on = connector.on;
                ui.push_id(("connector", &connector.id), |ui| {
                    if switch_line(ui, &connector.name, &mut on) {
                        choice = Some(CapabilityChoice::Connector(connector.id.clone(), on));
                    }
                });
            }
            choice
        })
        .inner;
    if let Some(choice) = choice {
        choose(ui, app, orb, &choice, problem_id);
    }
}

/// Make `choice` for the Orb `orb`, and keep why it failed under
/// `problem_id`. Returns whether it was made.
fn choose(
    ui: &Ui,
    app: &mut App,
    orb: &str,
    choice: &CapabilityChoice,
    problem_id: egui::Id,
) -> bool {
    let problem = app
        .choose_orb_capability(orb, choice)
        .err()
        .map(|error| error.message);
    let made = problem.is_none();
    ui.data_mut(|data| match problem {
        Some(problem) => {
            data.insert_temp(problem_id, problem);
        }
        None => data.remove::<String>(problem_id),
    });
    made
}

/// The Orb `orb`'s routines section in the Profile view. Hidden completely
/// when the Orb has no routines (in that case Suggested offers "Create a
/// routine"). Each row shows a clock icon, primary routine title, muted
/// schedule in plain words, a toggle switch, a hover-only remove button,
/// and a right-click Remove menu. A subtle `+` button on the heading starts
/// another routine conversationally.
pub(crate) fn routines(ui: &mut Ui, app: &mut App, orb: &str) {
    let Ok(shown) = app.orb_capabilities(orb) else {
        return;
    };
    if shown.default || shown.routines.is_empty() {
        return;
    }
    let lang = app.lang();
    let palette = Palette::of(ui.ctx());
    let heading = lang.pick("Routines", "Routines", "Rutinas");
    let create_label = lang.pick("Create a routine", "Créer une routine", "Crear una rutina");
    let problem_id = egui::Id::unique(("orb-routines-problem", orb));
    let mut choice: Option<CapabilityChoice> = None;
    let mut start_create = false;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = SPACE_8;
        ui.horizontal(|ui| {
            let builder = UiBuilder::new()
                .accessibility_role(Role::Heading)
                .accessibility_label(heading);
            ui.bounded_scope(builder, |ui| {
                ui.label(
                    RichText::new(heading)
                        .font(font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium))
                        .color(palette.muted_foreground),
                );
            });
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                if Btn::icon_only(icons::PLUS, create_label)
                    .size(Size::Sm)
                    .show(ui)
                    .clicked()
                {
                    start_create = true;
                }
            });
        });
        common::section_card(ui.ctx())
            .inner_margin(margin_xy(SPACE_12, SPACE_8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = SPACE_8;
                let problem: Option<String> = ui.data(|data| data.get_temp(problem_id));
                if let Some(problem) = problem.or_else(|| shown.routines_problem.clone()) {
                    alert(ui, &problem);
                }
                let builder = UiBuilder::new()
                    .accessibility_role(Role::List)
                    .accessibility_label(heading);
                ui.bounded_scope(builder, |ui| {
                    ui.spacing_mut().item_spacing.y = SPACE_8;
                    for (index, routine) in shown.routines.iter().enumerate() {
                        if index > 0 {
                            divider(ui);
                        }
                        let row_id = routine.id.as_deref().unwrap_or(routine.trigger.as_str());
                        ui.push_id(("routine-row", row_id, index), |ui| {
                            if let Some(picked) = routine_row(ui, routine, lang) {
                                choice = Some(picked);
                            }
                        });
                    }
                });
            });
    });
    if start_create {
        match app.start_create_routine(orb) {
            Ok(()) => {
                ui.data_mut(|data| data.remove::<String>(problem_id));
            }
            Err(error) => {
                ui.data_mut(|data| {
                    data.insert_temp(problem_id, error.message);
                });
            }
        }
    }
    if let Some(choice) = choice {
        choose(ui, app, orb, &choice, problem_id);
    }
}

/// One calm routine row: clock icon, title + muted schedule, toggle switch
/// (for named routines), hover-only `×` remove icon, and a right-click
/// Remove menu.
fn routine_row(ui: &mut Ui, routine: &OrbRoutine, lang: Lang) -> Option<CapabilityChoice> {
    let palette = Palette::of(ui.ctx());
    let remove_key = routine
        .id
        .clone()
        .unwrap_or_else(|| routine.trigger.clone());
    let remove_label = match lang {
        Lang::En => format!("Remove {}", routine.title),
        Lang::Fr => format!("Retirer {}", routine.title),
        Lang::Es => format!("Quitar {}", routine.title),
    };
    let remove_short = lang.pick("Remove", "Retirer", "Quitar");
    let hover_id = ui.scope_id().with("row-hovered");
    let was_hovered = ui
        .ctx()
        .data(|data| data.get_temp::<bool>(hover_id))
        .unwrap_or(false);
    let mut picked = None;
    let builder = UiBuilder::new()
        .accessibility_role(Role::ListItem)
        .accessibility_label(&routine.title);
    let scope = ui.bounded_scope(builder, |ui| {
        ui.horizontal(|ui| {
            ui.set_min_height(36.0);
            ui.spacing_mut().item_spacing.x = SPACE_8;
            let (icon_rect, _) =
                ui.allocate_exact_size(vec2(ICON_SMALL, ICON_SMALL), Sense::hover());
            let icon_color = if routine.enabled {
                palette.muted_foreground
            } else {
                palette.muted_foreground.gamma_multiply(0.55)
            };
            icons::paint(ui.painter(), icons::CLOCK, icon_rect, icon_color, false);

            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = SPACE_4;
                if let Some(id) = &routine.id {
                    let mut on = routine.enabled;
                    if common::switch(ui, &mut on, &routine.title, true).changed() {
                        picked = Some(CapabilityChoice::ToggleRoutine(id.clone(), on));
                    }
                }
                // Hover-only remove button (always clickable/focusable for
                // AccessKit and keyboard users, visually hidden at rest for
                // named routines; always visible for legacy triggers without a switch).
                let show_remove = routine.id.is_none() || was_hovered;
                let (btn_rect, btn_resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                btn_resp
                    .widget_info(|| WidgetInfo::labeled(Role::Button, true, remove_label.as_str()));
                let visible = show_remove || btn_resp.hovered() || btn_resp.has_focus();
                if visible && ui.is_rect_visible(btn_rect) {
                    if btn_resp.hovered() || btn_resp.is_pointer_button_down_on() {
                        ui.painter().rect_filled(
                            btn_rect,
                            control_sm_radius(),
                            palette.control_hover,
                        );
                    }
                    if btn_resp.has_focus() {
                        common::focus_ring(ui.painter(), btn_rect, control_sm_radius(), &palette);
                    }
                    let x_rect = Rect::from_center_size(btn_rect.center(), vec2(ICON_XS, ICON_XS));
                    icons::paint(
                        ui.painter(),
                        icons::CLOSE,
                        x_rect,
                        if btn_resp.hovered() {
                            palette.foreground
                        } else {
                            palette.muted_foreground
                        },
                        false,
                    );
                }
                if btn_resp.clicked() {
                    picked = Some(CapabilityChoice::RemoveRoutine(remove_key.clone()));
                }

                let title_resp = ui
                    .with_layout(Layout::top_down(egui::Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = spacing(ui.ctx()).gap_tight;
                        let title_color = if routine.enabled {
                            palette.foreground
                        } else {
                            palette.muted_foreground
                        };
                        let title = ui.add(
                            egui::Label::new(
                                RichText::new(&routine.title)
                                    .font(font(ui.ctx(), BODY_SIZE, Weight::Medium))
                                    .color(title_color),
                            )
                            .wrap()
                            .sense(Sense::click()),
                        );
                        if routine.words != routine.title {
                            let words = ui.add(
                                egui::Label::new(
                                    RichText::new(&routine.words)
                                        .size(SUPPORTING_SIZE)
                                        .color(palette.muted_foreground),
                                )
                                .wrap()
                                .sense(Sense::click()),
                            );
                            title.union(words)
                        } else {
                            title
                        }
                    })
                    .inner;
                egui::Popup::context_menu(&title_resp)
                    .style(crate::theme::menu_style)
                    .show(|ui| {
                        ui.set_width(140.0);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        if common::menu_item(
                            ui,
                            Some(icons::TRASH),
                            remove_short,
                            None,
                            false,
                            true,
                        )
                        .clicked()
                        {
                            picked = Some(CapabilityChoice::RemoveRoutine(remove_key.clone()));
                            ui.close();
                        }
                    });
            });
        });
    });
    let row_rect = scope.response.rect;
    let pointer_in_row = ui.rect_contains_pointer(row_rect);
    ui.ctx()
        .data_mut(|data| data.insert_temp(hover_id, pointer_in_row));
    picked
}

/// A full-width hairline divider separating rows inside the capabilities card.
fn divider(ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HAIRLINE), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(HAIRLINE, palette.border),
    );
}

/// A switch with its label at the start of its line. A long label wraps,
/// and the switch sits beside its middle.
fn switch_line(ui: &mut Ui, label: &str, on: &mut bool) -> bool {
    let palette = Palette::of(ui.ctx());
    ui.horizontal(|ui| {
        ui.set_min_height(LINE);
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            let flipped = common::switch(ui, on, label, true).changed();
            ui.add_space(SPACE_4);
            ui.with_layout(Layout::left_to_right(egui::Align::Center), |ui| {
                let label = RichText::new(label)
                    .size(BODY_SIZE)
                    .color(palette.foreground);
                ui.add(egui::Label::new(label).wrap());
            });
            flipped
        })
        .inner
    })
    .inner
}

/// Runs on: the places the Orb may run on.
fn runs_on(ui: &mut Ui, shown: &OrbCapabilities) -> Option<CapabilityChoice> {
    let lang = common::lang(ui.ctx());
    let current = shown.runs_on.iter().find(|place| place.current);
    let value = current.map_or(
        lang.pick("Anywhere", "Partout", "En todas partes"),
        |place| place.name.as_str(),
    );
    let font = crate::theme::font(ui.ctx(), BODY_SIZE, crate::theme::Weight::Regular);
    let widest = shown
        .runs_on
        .iter()
        .map(|place| {
            let name = place.name.clone();
            let name = ui
                .painter()
                .layout_no_wrap(name, font.clone(), egui::Color32::PLACEHOLDER);
            name.size().x
        })
        .fold(0.0_f32, f32::max);
    let menu = Menu {
        label: lang.pick("Runs on", "S'exécute sur", "Se ejecuta en"),
        value,
        width: (widest + 44.0).ceil().clamp(180.0, 260.0),
        popup: HasPopup::Listbox,
    };
    menu_line(ui, &menu, |ui| {
        let mut picked = None;
        for place in &shown.runs_on {
            if common::menu_item(ui, None, &place.name, None, place.current, true).clicked() {
                picked = Some(CapabilityChoice::RunsOn(place.id.clone()));
            }
        }
        picked
    })
}

/// Access: how far the Orb goes before it asks you, with the levels Chat's
/// message box offers.
fn access_line(ui: &mut Ui, shown: &OrbCapabilities) -> Option<CapabilityChoice> {
    let lang = common::lang(ui.ctx());
    let level = shown.access();
    let room = ui.ctx().content_rect().width() - SPACE_16;
    let menu = Menu {
        label: access::title(lang),
        value: access::name(level, lang),
        width: access::WIDTH.min(room) - SPACE_8,
        popup: HasPopup::Menu,
    };
    menu_line(ui, &menu, |ui| {
        access::levels(ui, level, lang, |_, _| {}).map(CapabilityChoice::Access)
    })
}

/// A setting's line whose button opens a menu.
struct Menu<'a> {
    label: &'a str,
    value: &'a str,
    /// The menu's width inside its frame.
    width: f32,
    popup: HasPopup,
}

/// `menu`'s label, then a button with its value that opens a menu of what
/// `rows` draws, and closes it once `rows` returns a pick. The button goes
/// under the label in a panel too narrow for both.
fn menu_line<T>(
    ui: &mut Ui,
    menu: &Menu<'_>,
    rows: impl FnOnce(&mut Ui) -> Option<T>,
) -> Option<T> {
    let palette = Palette::of(ui.ctx());
    let mut picked = None;
    let name = RichText::new(menu.label)
        .size(BODY_SIZE)
        .color(palette.foreground);
    let button = Btn::new(menu.value)
        .variant(Variant::Secondary)
        .size(Size::Sm);
    let width = button.measure(ui) + 16.0;
    let name_width = egui::WidgetText::from(name.clone())
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Body,
        )
        .size()
        .x;
    let stacked = name_width + SPACE_8 + width > ui.available_width();
    if stacked {
        ui.label(name.clone());
    }
    ui.horizontal(|ui| {
        ui.set_min_height(LINE);
        if !stacked {
            ui.label(name);
        }
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            let trigger = button.width(width).show(ui);
            let caret = Rect::from_center_size(
                pos2(trigger.rect.right() - 16.0, trigger.rect.center().y),
                vec2(ICON_XS, ICON_XS),
            );
            icons::paint(
                ui.painter(),
                icons::CARET_DOWN,
                caret,
                palette.muted_foreground,
                false,
            );
            ui.ctx().accesskit_node_builder(trigger.id, |node| {
                node.set_role(Role::ComboBox);
                node.set_label(menu.label);
                node.set_value(menu.value);
                node.set_has_popup(menu.popup);
            });
            egui::Popup::menu(&trigger)
                .width(menu.width + SPACE_8)
                .frame(common::menu_frame(ui.ctx()))
                .align(egui::RectAlign::BOTTOM_END)
                .gap(SPACE_4)
                .show(|ui| {
                    ui.set_width(menu.width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    picked = rows(ui);
                    if picked.is_some() {
                        ui.close();
                    }
                });
        });
    });
    picked
}

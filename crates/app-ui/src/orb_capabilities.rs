//! The part of an Orb's panel that widens what it may do: Runs on, Ask
//! before changes, Full access and the MCP servers it may use (ADR 0009, as
//! changed on 2026-12-13).
//! The AI plugin places it and Noura draws it and answers it, so no
//! plugin can flip these switches. A change here signs a new grant in the
//! same step, with no screen of its own. The default Orb shows Ask before
//! changes and Full access.

use app_core::{App, CapabilityChoice, OrbCapabilities, i18n::Lang};
use egui::{Layout, RichText, Sense, Stroke, Ui, UiBuilder, accesskit::Role, vec2};

use crate::{
    ai::alert,
    common::{self, Btn, NodeBounds, Size, Variant},
    theme::{BODY_SIZE, HAIRLINE, ICON_XS, Palette, SPACE_4, SPACE_8, SPACE_12, SUPPORTING_SIZE},
};

/// The one line under Full access, which is also its description.
pub(crate) fn full_access_line(lang: Lang) -> &'static str {
    lang.pick(
        "Acts without asking, outside the workspace too. Payments still ask.",
        "Agit sans demander, même hors de l'espace de travail. Les paiements demandent encore votre accord.",
        "Actúa sin preguntar, también fuera del espacio de trabajo. Los pagos aún piden tu permiso.",
    )
}

/// The height of a setting's line, as the panel's other settings have.
const LINE: f32 = 28.0;

/// The controls for the Orb `orb`.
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
            let mut ask = shown.ask_before_changes;
            if switch_line(
                ui,
                lang.pick(
                    "Ask before changes",
                    "Demander avant de modifier",
                    "Preguntar antes de cambiar",
                ),
                None,
                &mut ask,
            ) {
                choice = Some(CapabilityChoice::AskBeforeChanges(ask));
            }
            divider(ui);
            let mut full = shown.full_access;
            if switch_line(
                ui,
                lang.pick("Full access", "Accès complet", "Acceso total"),
                Some(full_access_line(lang)),
                &mut full,
            ) {
                choice = Some(CapabilityChoice::FullAccess(full));
            }
            if !shown.connectors.is_empty() {
                divider(ui);
                common::muted(ui, crate::connected_tools::short_heading(lang));
            }
            for connector in &shown.connectors {
                let mut on = connector.on;
                ui.push_id(("connector", &connector.id), |ui| {
                    if switch_line(ui, &connector.name, None, &mut on) {
                        choice = Some(CapabilityChoice::Connector(connector.id.clone(), on));
                    }
                });
            }
            choice
        })
        .inner;
    if let Some(choice) = choice {
        let problem = app
            .choose_orb_capability(orb, &choice)
            .err()
            .map(|error| error.message);
        ui.data_mut(|data| match problem {
            Some(problem) => {
                data.insert_temp(problem_id, problem);
            }
            None => data.remove::<String>(problem_id),
        });
    }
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

/// A switch with its label at the start of its line, and `line` under the
/// label when it has one, which also describes the switch.
fn switch_line(ui: &mut Ui, label: &str, line: Option<&str>, on: &mut bool) -> bool {
    let palette = Palette::of(ui.ctx());
    let mut flipped = false;
    ui.horizontal_top(|ui| {
        let switch_width = 32.0;
        let width = (ui.available_width() - switch_width - SPACE_12).max(0.0);
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = SPACE_4;
            ui.set_min_height(LINE);
            ui.label(
                RichText::new(label)
                    .size(BODY_SIZE)
                    .color(palette.foreground),
            );
            if let Some(line) = line {
                ui.label(
                    RichText::new(line)
                        .size(SUPPORTING_SIZE)
                        .color(palette.muted_foreground),
                );
            }
        });
        ui.with_layout(Layout::right_to_left(egui::Align::Min), |ui| {
            ui.allocate_ui(vec2(switch_width, LINE), |ui| {
                ui.centered_and_justified(|ui| {
                    let response = common::switch(ui, on, label, true);
                    if let Some(line) = line {
                        let line = line.to_owned();
                        ui.ctx().accesskit_node_builder(response.id, |node| {
                            node.set_description(line);
                        });
                    }
                    flipped = response.changed();
                });
            });
        });
    });
    flipped
}

/// Runs on: its label, then a button with the place the Orb runs on that
/// opens a menu of the places it may run on.
fn runs_on(ui: &mut Ui, shown: &OrbCapabilities) -> Option<CapabilityChoice> {
    let lang = crate::common::lang(ui.ctx());
    let palette = Palette::of(ui.ctx());
    let runs_on_label = lang.pick("Runs on", "S'exécute sur", "Se ejecuta en");
    let current = shown.runs_on.iter().find(|place| place.current);
    let label = current.map_or(
        lang.pick("Anywhere", "Partout", "En todas partes"),
        |place| place.name.as_str(),
    );
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.set_min_height(LINE);
        ui.label(
            RichText::new(runs_on_label)
                .size(BODY_SIZE)
                .color(palette.foreground),
        );
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            let button = Btn::new(label).variant(Variant::Secondary).size(Size::Sm);
            let width = button.measure(ui) + 16.0;
            let trigger = button.width(width).show(ui);
            let caret = egui::Rect::from_center_size(
                egui::pos2(trigger.rect.right() - 16.0, trigger.rect.center().y),
                vec2(ICON_XS, ICON_XS),
            );
            crate::icons::paint(
                ui.painter(),
                crate::icons::CARET_DOWN,
                caret,
                palette.muted_foreground,
                false,
            );
            let value = label.to_owned();
            ui.ctx().accesskit_node_builder(trigger.id, |node| {
                node.set_role(Role::ComboBox);
                node.set_label(runs_on_label);
                node.set_value(value);
                node.set_has_popup(egui::accesskit::HasPopup::Listbox);
            });
            let label_font = crate::theme::font(ui.ctx(), BODY_SIZE, crate::theme::Weight::Regular);
            let widest = shown
                .runs_on
                .iter()
                .map(|place| {
                    ui.painter()
                        .layout_no_wrap(
                            place.name.clone(),
                            label_font.clone(),
                            egui::Color32::PLACEHOLDER,
                        )
                        .size()
                        .x
                })
                .fold(0.0_f32, f32::max);
            let inner_width = (widest + 44.0).ceil().clamp(180.0, 260.0);
            egui::Popup::menu(&trigger)
                .width(inner_width + SPACE_8)
                .frame(common::menu_frame(ui.ctx()))
                .align(egui::RectAlign::BOTTOM_END)
                .gap(SPACE_4)
                .show(|ui| {
                    ui.set_width(inner_width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for place in &shown.runs_on {
                        if common::menu_item(ui, None, &place.name, None, place.current, true)
                            .clicked()
                        {
                            picked = Some(CapabilityChoice::RunsOn(place.id.clone()));
                            ui.close();
                        }
                    }
                });
        });
    });
    picked
}

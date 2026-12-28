//! What a plugin may do: the row on its page in Settings, and the dialog
//! the row opens, with a switch per permission.
//!
//! A switch takes effect at once and needs no restart. A new build that
//! asks for more shows on the row, and the dialog starts with it.

use super::{capabilities, keep_version_label, status_badge};
use crate::common::{Btn, NodeBounds, Size, Variant};
use crate::theme::{Palette, SPACE_8, SPACE_12, SPACE_16, SPACE_48, SUPPORTING_SIZE, margin};
use app_core::i18n::Lang;
use app_core::{App, CapabilityLine, Grant, PluginAction, PluginRow};
use egui::{Id, RichText, Stroke, Ui, UiBuilder, accesskit::Role};

/// The dialog's width, in a window with room for it.
const WIDTH: f32 = 440.0;
/// What the dialog and the window's edges take around the list.
const AROUND: egui::Vec2 = egui::vec2(80.0, 200.0);

/// How tall the fade over a list that goes on is.
const FADE: f32 = 32.0;

/// Whether `row` has anything for the dialog to show.
pub(super) fn any(row: &PluginRow) -> bool {
    !(row.approved.is_empty() && row.revoked.is_empty() && row.update.is_empty())
}

/// The names of the permissions tell a plugin's author which line of
/// their manifest each one is, so only a plugin from a folder has them.
fn has_author_here(row: &PluginRow) -> bool {
    row.folder.is_some() && !row.shipped && !row.built_by_ai
}

/// The row's label and its button.
pub(super) fn row(ui: &mut Ui, app: &mut App, row: &PluginRow) {
    let lang = app.lang();
    let waits = !row.update.is_empty() && !row.preparing;
    let button = if waits {
        Btn::new(lang.pick("Review", "Examiner", "Revisar")).variant(Variant::Default)
    } else {
        Btn::new(lang.pick("Modify", "Modifier", "Modificar"))
    }
    .size(Size::Sm);
    let title = lang.pick("Permissions", "Autorisations", "Permisos");
    let pressed = super::card_row(
        ui,
        button.measure(ui),
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_8;
                ui.label(title);
                if waits {
                    status_badge(
                        ui,
                        lang.pick("Needs approval", "À approuver", "Por aprobar"),
                        true,
                    );
                }
            });
        },
        |ui| button.show(ui),
    );
    let label = format!(
        "{} : {title}",
        if waits {
            lang.pick("Review", "Examiner", "Revisar")
        } else {
            lang.pick("Modify", "Modifier", "Modificar")
        }
    );
    let label = match lang {
        Lang::Fr => label,
        Lang::En | Lang::Es => label.replace(" : ", ": "),
    };
    ui.ctx()
        .accesskit_node_builder(pressed.id, |node| node.set_label(label));

    let key = Id::unique(("plugin-permissions", &row.id));
    let was_open = ui.data(|data| data.get_temp::<bool>(key).unwrap_or(false));
    super::take_focus_back(&pressed);
    if !was_open && !pressed.clicked() {
        return;
    }
    let open = dialog(ui, app, row, key, !was_open, title);
    ui.data_mut(|data| {
        if open {
            data.insert_temp(key, true);
        } else {
            data.remove::<bool>(key);
        }
    });
    if !open {
        super::give_focus_back(&pressed);
    }
}

/// The dialog. Returns whether it stays open.
fn dialog(ui: &Ui, app: &mut App, row: &PluginRow, id: Id, opened: bool, title: &str) -> bool {
    let lang = app.lang();
    let names = has_author_here(row);
    let width = WIDTH.min(ui.ctx().content_rect().width() - AROUND.x);
    let height = crate::toasts::height_for_dialog(ui.ctx(), width + SPACE_48);
    let mut action = None;
    let mut done = false;
    let modal = crate::common::dialog(ui.ctx(), id).show(ui.ctx(), |ui| {
        let builder = UiBuilder::new()
            .accessibility_role(Role::Dialog)
            .accessibility_label(title);
        ui.bounded_scope(builder, |ui| {
            ui.set_width(width);
            crate::common::dialog_title(ui, title);
            ui.add_space(SPACE_8);
            let list = egui::ScrollArea::vertical()
                .max_height((height - AROUND.y).max(80.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    // Clear of the scroll bar, and room for a focus ring.
                    let inner = egui::Margin {
                        left: 0,
                        right: SPACE_12 as i8,
                        top: 2,
                        bottom: 2,
                    };
                    egui::Frame::new().inner_margin(inner).show(ui, |ui| {
                        if !row.update.is_empty() && !row.preparing {
                            action = waiting(ui, row, names, lang);
                            ui.add_space(SPACE_12);
                        }
                        if let Some(change) = switches(ui, row, names, lang) {
                            action = Some(change);
                        }
                    });
                });
            let below =
                list.content_size.y - list.state.clamped_offset().y - list.inner_rect.height();
            if below > 1.0 {
                fade_below(ui, list.inner_rect);
            }
            let pressed = crate::common::dialog_footer(
                ui,
                vec![Btn::new(lang.pick("Done", "Terminé", "Listo"))],
            );
            // The review's buttons go with it once you answer.
            let answered = matches!(
                action,
                Some(PluginAction::ApproveUpdate | PluginAction::DeclineUpdate)
            );
            if opened || answered {
                pressed[0].request_focus();
            }
            done = pressed[0].clicked();
        });
    });
    crate::escape::keep(ui.ctx(), modal.response.layer_id);
    // Settings says why a change failed, under this dialog.
    let failed = action.is_some_and(|action| !app.act_on_plugin(&row.id, action));
    !(done || failed || modal.should_close())
}

/// Fade the bottom of `list` out, where more of it waits below.
fn fade_below(ui: &Ui, list: egui::Rect) {
    let rect = list.with_min_y(list.bottom() - FADE);
    let color = Palette::of(ui.ctx()).popover;
    let clear = egui::Color32::TRANSPARENT;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), clear);
    mesh.colored_vertex(rect.right_top(), clear);
    mesh.colored_vertex(rect.left_bottom(), color);
    mesh.colored_vertex(rect.right_bottom(), color);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// What a new build asks for beyond the installed one, with the answers.
fn waiting(ui: &mut Ui, row: &PluginRow, names: bool, lang: Lang) -> Option<PluginAction> {
    let title = lang.pick(
        "The new version also asks to:",
        "La nouvelle version demande aussi à :",
        "La nueva versión también solicita:",
    );
    let mut action = None;
    let builder = UiBuilder::new()
        .accessibility_role(Role::Group)
        .accessibility_label(title);
    ui.bounded_scope(builder, |ui| {
        crate::common::callout_frame(ui.ctx())
            .inner_margin(margin(SPACE_16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(title);
                capabilities(ui, &row.update, names, lang);
                ui.add_space(SPACE_8);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    if Btn::new(&keep_version_label(row, lang))
                        .size(Size::Sm)
                        .show(ui)
                        .clicked()
                    {
                        action = Some(PluginAction::DeclineUpdate);
                    }
                    if Btn::new(lang.pick(
                        "Allow and install",
                        "Autoriser et installer",
                        "Permitir e instalar",
                    ))
                    .variant(Variant::Default)
                    .size(Size::Sm)
                    .show(ui)
                    .clicked()
                    {
                        action = Some(PluginAction::ApproveUpdate);
                    }
                });
            });
    });
    action
}

/// Each permission `row` has or had, and whether it has it now. The order
/// is by name, so a line stays in place when you turn it off.
fn lines(row: &PluginRow) -> Vec<(&CapabilityLine, bool)> {
    let on = row.approved.iter().map(|line| (line, true));
    let off = row.revoked.iter().map(|line| (line, false));
    let mut lines: Vec<_> = on.chain(off).collect();
    lines.sort_by(|(a, _), (b, _)| (&a.name, &a.description).cmp(&(&b.name, &b.description)));
    lines
}

/// The permissions, each with a switch. Returns what you changed.
fn switches(ui: &mut Ui, row: &PluginRow, names: bool, lang: Lang) -> Option<PluginAction> {
    let palette = Palette::of(ui.ctx());
    let offers_tools = row.approved.iter().any(|line| line.name == "tools");
    let mut action = None;
    ui.spacing_mut().item_spacing.y = 0.0;
    for (index, (line, on)) in lines(row).into_iter().enumerate() {
        if index > 0 {
            let y = ui.cursor().top();
            ui.painter().hline(
                ui.max_rect().x_range(),
                y,
                Stroke::new(crate::theme::HAIRLINE, palette.border),
            );
        }
        let text = lang.message(&line.description);
        ui.push_id(&line.grant, |ui| {
            egui::Frame::new()
                .inner_margin(crate::theme::margin_xy(0.0, SPACE_12))
                .show(ui, |ui| {
                    super::text_and_control(
                        ui,
                        crate::common::SWITCH.x,
                        |ui| {
                            ui.add(egui::Label::new(text.as_ref()).wrap());
                            if names {
                                ui.label(
                                    RichText::new(&line.name)
                                        .size(SUPPORTING_SIZE)
                                        .color(palette.muted_foreground),
                                );
                            }
                        },
                        |ui| {
                            // A tool can run without asking only while the
                            // plugin may offer tools.
                            let enabled = offers_tools || !matches!(line.grant, Grant::ReadOnly(_));
                            let mut now = on;
                            let switch = crate::common::switch(ui, &mut now, &text, enabled);
                            if switch.gained_focus() {
                                switch.scroll_to_me(None);
                            }
                            if now != on {
                                let grant = line.grant.clone();
                                action = Some(if now {
                                    PluginAction::Allow(grant)
                                } else {
                                    PluginAction::Revoke(grant)
                                });
                            }
                        },
                    );
                });
        });
    }
    action
}

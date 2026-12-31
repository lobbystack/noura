//! The circular download button in the slim rail once an update is ready,
//! installing, restarting, or failed after a check you started.

use egui::{
    Color32, Context, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, WidgetInfo,
    accesskit::Role, pos2, vec2,
};

use app_core::{App, UpdateStatus};

use crate::common::message;
use crate::icons;
use crate::theme::{Palette, RAIL_ITEM, anim_time, control_radius};

/// `CIRCLE_ARROW_DOWN` fills 19.5/24 of its viewBox; 28 px yields a ~22.75 px
/// visible circle that optically matches the 20 px square workspace mark below.
const UPDATE_ICON_SIZE: f32 = 28.0;
const UPDATE_CIRCLE_RADIUS: f32 = UPDATE_ICON_SIZE * (9.75 / 24.0);

enum RailUpdateClick {
    Restart,
    Check,
}

/// The slim rail's circular down-arrow update button, directly above the
/// workspace switcher. Shown only when an update is ready, installing,
/// restarting, or failed after a check you started.
pub(crate) fn rail_button(ui: &mut Ui, app: &mut App) {
    if !app.updates().show_in_rail() {
        return;
    }
    let updates = app.updates();
    let status = updates.status();
    let busy = updates.is_busy();
    let lang = app.lang();
    let (label, tooltip, enabled, working, click) = match &status {
        UpdateStatus::Ready {
            version, problem, ..
        } => {
            let label = match lang {
                app_core::i18n::Lang::En => format!("Restart to update to {version}"),
                app_core::i18n::Lang::Fr => format!("Redémarrer pour passer à {version}"),
                app_core::i18n::Lang::Es => format!("Reiniciar para actualizar a {version}"),
            };
            let tooltip = problem.as_deref().map_or_else(
                || label.clone(),
                |problem| message(ui.ctx(), problem).into_owned(),
            );
            (label, tooltip, !busy, false, Some(RailUpdateClick::Restart))
        }
        UpdateStatus::Installing { version } => {
            let text = match lang {
                app_core::i18n::Lang::En => format!("Installing update {version}…"),
                app_core::i18n::Lang::Fr => format!("Installation de la mise à jour {version}…"),
                app_core::i18n::Lang::Es => format!("Instalando actualización {version}…"),
            };
            (text.clone(), text, false, true, None)
        }
        UpdateStatus::Restarting { .. } => {
            let text = lang
                .pick("Restarting…", "Redémarrage…", "Reiniciando…")
                .to_owned();
            (text.clone(), text, false, true, None)
        }
        UpdateStatus::Failed { message: err } => {
            let label = lang
                .pick(
                    "Retry update",
                    "Réessayer la mise à jour",
                    "Reintentar actualización",
                )
                .to_owned();
            let tooltip = message(ui.ctx(), err).into_owned();
            (label, tooltip, !busy, false, Some(RailUpdateClick::Check))
        }
        _ => return,
    };

    let id = Id::unique("rail-update");
    let rect = ui.allocate_space(vec2(RAIL_ITEM, RAIL_ITEM)).1;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &label));
    if matches!(
        &status,
        UpdateStatus::Failed { .. }
            | UpdateStatus::Ready {
                problem: Some(_),
                ..
            }
    ) {
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_description(tooltip.clone());
        });
    }
    let palette = Palette::of(ui.ctx());
    if ui.is_rect_visible(rect) {
        let time = anim_time(ui.ctx(), 0.14);
        let hovered = enabled && response.hovered();
        let hover_t = if time == 0.0 {
            f32::from(hovered)
        } else {
            ui.ctx()
                .animate_bool_with_time(id.with("hover"), hovered, time)
        };
        let painter = ui.painter();
        let corner = control_radius();
        let pressed = enabled && response.is_pointer_button_down_on();
        if pressed {
            painter.rect_filled(
                rect,
                corner,
                crate::common::mix(palette.sidebar_accent, palette.foreground, 0.06),
            );
        } else if hover_t > 0.01 {
            painter.rect_filled(
                rect,
                corner,
                crate::common::mix(Color32::TRANSPARENT, palette.sidebar_accent, hover_t),
            );
        }
        if response.has_focus() {
            crate::common::focus_ring(painter, rect, corner, &palette);
        }
        let color = if pressed {
            crate::common::mix(palette.brand, palette.foreground, 0.12)
        } else {
            palette.brand
        };
        let square =
            Rect::from_center_size(rect.center(), vec2(UPDATE_ICON_SIZE, UPDATE_ICON_SIZE));
        icons::paint(painter, icons::CIRCLE_ARROW_DOWN, square, color, true);
        if working && anim_time(ui.ctx(), 1.0) > 0.0 {
            paint_progress_arc(
                ui.ctx(),
                painter,
                rect.center(),
                UPDATE_CIRCLE_RADIUS + 2.0,
                color,
            );
        }
    }
    if response.on_hover_text(tooltip).clicked()
        && let Some(click) = click
    {
        match click {
            RailUpdateClick::Restart => app.restart_to_update(),
            RailUpdateClick::Check => app.check_for_updates(),
        }
    }
}

fn paint_progress_arc(ctx: &Context, painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    const STEPS: usize = 12;
    let start = ctx.input(|input| input.time) as f32 * 4.0;
    let sweep = std::f32::consts::FRAC_PI_2;
    let points: Vec<Pos2> = (0..=STEPS)
        .map(|step| {
            let angle = start + sweep * (step as f32 / STEPS as f32);
            pos2(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            )
        })
        .collect();
    painter.add(Shape::line(points, Stroke::new(1.5, color)));
    ctx.request_repaint();
}

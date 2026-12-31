//! Settings' Updates section, and the circular download button in the slim
//! rail once an update is ready, installing, restarting, or failed after a
//! check you started.

use egui::{
    Color32, Context, Id, Painter, Pos2, Rect, RichText, Sense, Shape, Spinner, Stroke, Ui,
    UiBuilder, Widget, WidgetInfo, accesskit::Role, pos2, vec2,
};

use app_core::{App, UpdateStatus};

use crate::common::{Btn, NodeBounds, callout_frame, description, message, primary_button};
use crate::icons;
use crate::theme::{
    ICON as ICON_SIZE, Palette, RAIL_ITEM, SPACE_12, anim_time, control_radius, margin,
};

/// The Updates section: the running version, Check for updates and where
/// updating stands, or Restart to update once a new version is ready.
pub(crate) fn update_settings(ui: &mut Ui, app: &mut App) {
    let lang = app.lang();
    let updates = app.updates();
    let version = updates.current_version();
    let status = updates.status();
    let busy = updates.is_busy();
    let palette = Palette::of(ui.ctx());

    if let UpdateStatus::Unavailable { reason } = &status {
        let reason = lang.message(reason);
        let label = match lang {
            app_core::i18n::Lang::En => format!("Version {version}. {reason}"),
            app_core::i18n::Lang::Fr => format!("Version {version}. {reason}"),
            app_core::i18n::Lang::Es => format!("Versión {version}. {reason}"),
        };
        description(ui, &label);
        return;
    }
    let version_line = match lang {
        app_core::i18n::Lang::En | app_core::i18n::Lang::Fr => format!("Version {version}"),
        app_core::i18n::Lang::Es => format!("Versión {version}"),
    };
    description(ui, &version_line);

    if let UpdateStatus::Ready {
        version: ready,
        notes,
        problem,
    } = &status
    {
        callout_frame(ui.ctx())
            .inner_margin(margin(SPACE_12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let ready_line = match lang {
                    app_core::i18n::Lang::En => format!("Version {ready} is ready"),
                    app_core::i18n::Lang::Fr => format!("La version {ready} est prête"),
                    app_core::i18n::Lang::Es => format!("La versión {ready} está lista"),
                };
                ui.label(RichText::new(ready_line).strong());
                if let Some(notes) = notes {
                    description(ui, notes);
                }
                if let Some(problem) = problem {
                    alert(ui, problem, &palette);
                }
                if primary_button(
                    ui,
                    lang.pick(
                        "Restart to update",
                        "Redémarrer pour mettre à jour",
                        "Reiniciar para actualizar",
                    ),
                    !busy,
                )
                .clicked()
                {
                    app.restart_to_update();
                }
            });
        return;
    }

    ui.horizontal(|ui| {
        let working = busy
            || matches!(
                status,
                UpdateStatus::Installing { .. } | UpdateStatus::Restarting { .. }
            );
        if Btn::new(lang.pick(
            "Check for updates",
            "Rechercher des mises à jour",
            "Buscar actualizaciones",
        ))
        .enabled(!working)
        .show(ui)
        .clicked()
        {
            app.check_for_updates();
        }
        if working {
            Spinner::new().ui(ui).accessible_name(lang.pick(
                "Updating",
                "Mise à jour",
                "Actualizando",
            ));
        }
        let text = match &status {
            UpdateStatus::Checking => Some(
                lang.pick(
                    "Checking for updates…",
                    "Recherche de mises à jour…",
                    "Buscando actualizaciones…",
                )
                .to_owned(),
            ),
            // As the legacy app said: Up to date as of 9:15 AM.
            UpdateStatus::UpToDate => Some(match app.updates().checked_at() {
                Some(at) => {
                    let names = crate::dates::DateNames::of(app.locale().as_deref());
                    up_to_date_as_of_in(&names, at.to_zoned(app.time_zone()).time(), lang)
                }
                None => lang
                    .pick(
                        "Noura is up to date.",
                        "Noura est à jour.",
                        "Noura está al día.",
                    )
                    .to_owned(),
            }),
            UpdateStatus::Downloading { version } => Some(match lang {
                app_core::i18n::Lang::En => format!("Downloading version {version}…"),
                app_core::i18n::Lang::Fr => format!("Téléchargement de la version {version}…"),
                app_core::i18n::Lang::Es => format!("Descargando la versión {version}…"),
            }),
            UpdateStatus::Installing { version } => Some(match lang {
                app_core::i18n::Lang::En => format!("Installing version {version}…"),
                app_core::i18n::Lang::Fr => format!("Installation de la version {version}…"),
                app_core::i18n::Lang::Es => format!("Instalando la versión {version}…"),
            }),
            UpdateStatus::Restarting { .. } => Some(
                lang.pick("Restarting…", "Redémarrage…", "Reiniciando…")
                    .to_owned(),
            ),
            _ => None,
        };
        let builder = UiBuilder::new().accessibility_role(Role::Status);
        ui.bounded_scope(builder, |ui| {
            if let Some(text) = text {
                description(ui, &text);
            }
        });
    });
    if let UpdateStatus::Failed { message } = &status {
        alert(ui, message, &palette);
    }
}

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
        let square = Rect::from_center_size(rect.center(), vec2(ICON_SIZE, ICON_SIZE));
        icons::paint(painter, icons::CIRCLE_ARROW_DOWN, square, color, false);
        if working && anim_time(ui.ctx(), 1.0) > 0.0 {
            paint_progress_arc(
                ui.ctx(),
                painter,
                rect.center(),
                ICON_SIZE / 2.0 + 2.0,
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

fn alert(ui: &mut Ui, text: &str, palette: &Palette) {
    let text = crate::common::message(ui.ctx(), text);
    let builder = UiBuilder::new().accessibility_role(Role::Alert);
    ui.bounded_scope(builder, |ui| {
        ui.add(egui::Label::new(RichText::new(text).color(palette.destructive)).wrap());
    });
}

/// Up to date as of the time `time`, in `names`' words, as a sentence: a
/// time that ends with a period, as `9:05 a.m.` does in Canadian English,
/// takes no second one.
#[cfg(test)]
fn up_to_date_as_of(names: &crate::dates::DateNames, time: jiff::civil::Time) -> String {
    up_to_date_as_of_in(names, time, app_core::i18n::Lang::En)
}

fn up_to_date_as_of_in(
    names: &crate::dates::DateNames,
    time: jiff::civil::Time,
    lang: app_core::i18n::Lang,
) -> String {
    let formatted = names.time(time);
    let line = match lang {
        app_core::i18n::Lang::En => format!("Up to date as of {formatted}"),
        app_core::i18n::Lang::Fr => format!("À jour, vérifié à {formatted}"),
        app_core::i18n::Lang::Es => format!("Actualizado a las {formatted}"),
    };
    if line.ends_with('.') {
        line
    } else {
        format!("{line}.")
    }
}

#[cfg(test)]
mod tests {
    use super::up_to_date_as_of;
    use crate::dates::DateNames;

    #[test]
    fn the_up_to_date_line_ends_with_one_period_in_every_locale() {
        let time = jiff::civil::time(9, 5, 0, 0);
        assert_eq!(
            up_to_date_as_of(&DateNames::of(Some("en-US")), time),
            "Up to date as of 9:05 AM."
        );
        assert_eq!(
            up_to_date_as_of(&DateNames::of(Some("en-CA")), time),
            "Up to date as of 9:05 a.m."
        );
        for locale in [
            "en-US", "en-CA", "en-GB", "en-AU", "en-IN", "fr-CA", "fr-FR", "es-ES", "es-MX",
            "es-US", "de-DE", "it-IT", "pt-BR", "nl-NL", "ja-JP", "ko-KR", "zh-CN",
        ] {
            let line = up_to_date_as_of(&DateNames::of(Some(locale)), time);
            assert!(line.ends_with('.'), "{locale}: {line}");
            assert!(!line.ends_with(".."), "{locale}: {line}");
        }
    }

    #[test]
    fn french_up_to_date_line_reads_naturally() {
        let time = jiff::civil::time(1, 37, 0, 0);
        assert_eq!(
            super::up_to_date_as_of_in(
                &DateNames::of(Some("fr-FR")),
                time,
                app_core::i18n::Lang::Fr
            ),
            "À jour, vérifié à 01:37."
        );
        assert_eq!(
            super::up_to_date_as_of_in(
                &DateNames::of(Some("fr-CA")),
                time,
                app_core::i18n::Lang::Fr
            ),
            "À jour, vérifié à 01 h 37."
        );
    }
}

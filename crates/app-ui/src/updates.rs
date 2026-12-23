//! Settings' Updates section, and the Restart offer every screen shows
//! once an update is ready.

use egui::{Align2, Area, Id, Order, RichText, Spinner, Ui, UiBuilder, Widget, accesskit::Role};

use app_core::{App, UpdateStatus};

use crate::common::{
    Btn, NodeBounds, TOAST_INSET, TOAST_WIDTH, Variant, callout_frame, description, notice_height,
    primary_button, toast_frame,
};
use crate::theme::{Palette, SPACE_0, SPACE_8, SPACE_12, SPACE_16, margin};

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
        let reason = if reason == "This build doesn't update itself." {
            lang.pick(
                "This build doesn't update itself.",
                "Cette version ne se met pas à jour automatiquement.",
                "Esta compilación no se actualiza automáticamente.",
            )
        } else if reason == "The Microsoft Store updates this copy." {
            lang.pick(
                "The Microsoft Store updates this copy.",
                "Le Microsoft Store met cette copie à jour.",
                "Microsoft Store actualiza esta copia.",
            )
        } else {
            reason.as_str()
        };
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

/// Offer Restart in the window's corner while an update waits, until the
/// person chooses Later.
pub(crate) fn restart_offer(ui: &mut Ui, app: &mut App) {
    if !app.updates().offers_restart() {
        return;
    }
    let UpdateStatus::Ready {
        version, problem, ..
    } = app.updates().status()
    else {
        return;
    };
    let busy = app.updates().is_busy();
    let palette = Palette::of(ui.ctx());
    let notice = notice_height(ui.ctx());
    let gap = if notice > 0.0 { SPACE_8 } else { SPACE_0 };
    Area::new(Id::unique("update-offer"))
        .order(Order::Foreground)
        .anchor(
            Align2::RIGHT_BOTTOM,
            [-TOAST_INSET, -(TOAST_INSET + notice + gap)],
        )
        .show(ui.ctx(), |ui| {
            let builder = UiBuilder::new().accessibility_role(Role::Status);
            ui.bounded_scope(builder, |ui| {
                toast_frame(ui.ctx()).show(ui, |ui| {
                    ui.set_width(TOAST_WIDTH - 2.0 * SPACE_16);
                    let lang = app.lang();
                    let ready_line = match lang {
                        app_core::i18n::Lang::En => format!("Noura {version} is ready"),
                        app_core::i18n::Lang::Fr => format!("Noura {version} est prêt"),
                        app_core::i18n::Lang::Es => format!("Noura {version} está listo"),
                    };
                    ui.label(RichText::new(ready_line).strong());
                    if let Some(problem) = &problem {
                        alert(ui, problem, &palette);
                    }
                    ui.horizontal(|ui| {
                        if primary_button(
                            ui,
                            lang.pick("Restart", "Redémarrer", "Reiniciar"),
                            !busy,
                        )
                        .clicked()
                        {
                            app.restart_to_update();
                        }
                        if Btn::new(lang.pick("Later", "Plus tard", "Más tarde"))
                            .variant(Variant::Ghost)
                            .show(ui)
                            .clicked()
                        {
                            app.hide_update_offer();
                        }
                    });
                });
            });
        });
}

fn alert(ui: &mut Ui, text: &str, palette: &Palette) {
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
        app_core::i18n::Lang::Fr => format!("À jour à {formatted}"),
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
}

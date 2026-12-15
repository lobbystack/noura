//! Settings' Updates section, and the Restart offer every screen shows
//! once an update is ready.

use egui::{
    Align2, Area, Frame, Id, Order, RichText, Spinner, Stroke, Ui, UiBuilder, Widget,
    accesskit::Role,
};

use app_core::{App, UpdateStatus};

use crate::theme::{SPACE_0, SPACE_8, SPACE_12, SPACE_16, margin};
use crate::{
    common::{
        Btn, NodeBounds, TOAST_INSET, TOAST_WIDTH, Variant, description, notice_height,
        primary_button, toast_frame,
    },
    theme::{Palette, radius},
};

/// The Updates section: the running version, Check for updates and where
/// updating stands, or Restart to update once a new version is ready.
pub(crate) fn update_settings(ui: &mut Ui, app: &mut App) {
    let updates = app.updates();
    let version = updates.current_version();
    let status = updates.status();
    let busy = updates.is_busy();
    let palette = Palette::of(ui.ctx());

    if let UpdateStatus::Unavailable { reason } = &status {
        description(ui, &format!("Version {version}. {reason}"));
        return;
    }
    description(ui, &format!("Version {version}"));

    if let UpdateStatus::Ready {
        version: ready,
        notes,
        problem,
    } = &status
    {
        Frame::new()
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(radius(1.0))
            .inner_margin(margin(SPACE_12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(format!("Version {ready} is ready")).strong());
                if let Some(notes) = notes {
                    description(ui, notes);
                }
                if let Some(problem) = problem {
                    alert(ui, problem, &palette);
                }
                if primary_button(ui, "Restart to update", !busy).clicked() {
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
        if Btn::new("Check for updates")
            .enabled(!working)
            .show(ui)
            .clicked()
        {
            app.check_for_updates();
        }
        if working {
            Spinner::new().ui(ui).accessible_name("Updating");
        }
        let text = match &status {
            UpdateStatus::Checking => Some("Checking for updates…".to_owned()),
            // As the legacy app said: Up to date as of 9:15 AM.
            UpdateStatus::UpToDate => Some(match app.updates().checked_at() {
                Some(at) => {
                    let names = crate::dates::DateNames::of(app.locale().as_deref());
                    up_to_date_as_of(&names, at.to_zoned(app.time_zone()).time())
                }
                None => "Noura is up to date.".to_owned(),
            }),
            UpdateStatus::Downloading { version } => {
                Some(format!("Downloading version {version}…"))
            }
            UpdateStatus::Installing { version } => Some(format!("Installing version {version}…")),
            UpdateStatus::Restarting { .. } => Some("Restarting…".to_owned()),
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
                    ui.label(RichText::new(format!("Noura {version} is ready")).strong());
                    if let Some(problem) = &problem {
                        alert(ui, problem, &palette);
                    }
                    ui.horizontal(|ui| {
                        if primary_button(ui, "Restart", !busy).clicked() {
                            app.restart_to_update();
                        }
                        if Btn::new("Later").variant(Variant::Ghost).show(ui).clicked() {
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
        ui.label(RichText::new(text).color(palette.destructive));
    });
}

/// Up to date as of the time `time`, in `names`' words, as a sentence: a
/// time that ends with a period, as `9:05 a.m.` does in Canadian English,
/// takes no second one.
fn up_to_date_as_of(names: &crate::dates::DateNames, time: jiff::civil::Time) -> String {
    let line = format!("Up to date as of {}", names.time(time));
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

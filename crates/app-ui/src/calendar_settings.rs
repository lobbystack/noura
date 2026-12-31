//! Calendar's import and CalDAV settings, drawn strictly inside
//! `Settings > Plugins > Calendar`.

use app_core::{App, CalDavStatus};
use egui::{Align, Color32, Layout, RichText, Sense, TextEdit, Ui, vec2};
use zeroize::Zeroizing;

use crate::{
    ai::alert,
    common::{self, Btn, Size, Variant, field_label, muted},
    dialogs::{Dialogs, Purpose},
    theme::{BODY_SIZE, Palette, ROW_HEIGHT, SPACE_4, SPACE_8, SUPPORTING_SIZE, Weight, font},
};

/// Form state kept while the user enters CalDAV credentials.
#[derive(Default)]
pub(crate) struct CalendarSettingsView {
    server_url: String,
    username: String,
    password: Zeroizing<String>,
}

impl CalendarSettingsView {
    fn clear_password(&mut self) {
        self.password = Zeroizing::new(String::new());
    }
}

/// Render the `Import .ics` row inside Calendar's top settings card.
pub(crate) fn import_row(ui: &mut Ui, lang: app_core::i18n::Lang, dialogs: &mut Dialogs) {
    let mut pick = false;
    common::settings_row(ui, |ui| {
        field_label(
            ui,
            lang.pick("Import .ics", "Importer .ics", "Importar .ics"),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            pick = Btn::new(lang.pick("Import\u{2026}", "Importer\u{2026}", "Importar\u{2026}"))
                .variant(Variant::Secondary)
                .size(Size::Sm)
                .show(ui)
                .clicked();
        });
    });
    if pick {
        let title = lang.pick(
            "Choose a calendar file",
            "Choisir un fichier de calendrier",
            "Elegir un archivo de calendario",
        );
        dialogs.ask(ui.ctx(), Purpose::ImportCalendar, title);
    }
}

/// Render the `CalDAV` card under `Settings > Plugins > Calendar`.
pub(crate) fn caldav_section(ui: &mut Ui, app: &mut App, view: &mut CalendarSettingsView) {
    let lang = app.lang();
    let title = lang.pick("CalDAV", "CalDAV", "CalDAV");
    let status = app.caldav_status();
    crate::settings::card_group(ui, title, |ui| {
        if status.connected {
            connected_body(ui, app, view, &status);
        } else {
            connect_form(ui, app, view, &status);
        }
    });
}

fn connect_form(
    ui: &mut Ui,
    app: &mut App,
    view: &mut CalendarSettingsView,
    status: &CalDavStatus,
) {
    let lang = app.lang();
    let url_label = lang.pick("Server URL", "URL du serveur", "URL del servidor");
    field_label(ui, url_label);
    ui.add(
        TextEdit::singleline(&mut view.server_url)
            .hint_text("https://caldav.icloud.com")
            .desired_width(f32::INFINITY),
    )
    .accessible_name(url_label);

    let user_label = lang.pick("Username", "Nom d'utilisateur", "Usuario");
    field_label(ui, user_label);
    ui.add(TextEdit::singleline(&mut view.username).desired_width(f32::INFINITY))
        .accessible_name(user_label);

    let password_label = lang.pick("Password", "Mot de passe", "Contraseña");
    field_label(ui, password_label);
    ui.add(
        TextEdit::singleline(&mut *view.password)
            .password(true)
            .desired_width(f32::INFINITY),
    )
    .accessible_name(password_label);

    let can_connect = !status.syncing
        && !view.server_url.trim().is_empty()
        && !view.username.trim().is_empty()
        && !view.password.is_empty();
    let connect_label = if status.syncing {
        lang.pick(
            "Connecting\u{2026}",
            "Connexion\u{2026}",
            "Conectando\u{2026}",
        )
    } else {
        lang.pick("Connect", "Connecter", "Conectar")
    };
    if Btn::new(connect_label)
        .variant(Variant::Default)
        .size(Size::Sm)
        .enabled(can_connect)
        .show(ui)
        .clicked()
    {
        app.caldav_connect(&view.server_url, &view.username, &view.password);
        view.clear_password();
    }

    if let Some(error) = &status.error {
        alert(ui, error);
    }
}

fn connected_body(
    ui: &mut Ui,
    app: &mut App,
    view: &mut CalendarSettingsView,
    status: &CalDavStatus,
) {
    let lang = app.lang();
    let palette = Palette::of(ui.ctx());

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = SPACE_4;
        ui.label(RichText::new(&status.server_url).font(font(ui.ctx(), BODY_SIZE, Weight::Medium)));
        muted(ui, &status.username);
    });

    let mut toggles = Vec::new();
    let dark = ui.visuals().dark_mode;
    for cal in &status.calendars {
        let mut enabled = cal.enabled;
        common::centered_row(ui, ROW_HEIGHT, |ui| {
            ui.spacing_mut().item_spacing.x = SPACE_8;
            let (dot_rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
            ui.painter().circle_filled(
                dot_rect.center(),
                4.0,
                dot_color(&cal.color, dark, &palette),
            );
            field_label(ui, &cal.name);
            if cal.supports_tasks && !cal.supports_events {
                ui.label(
                    RichText::new(lang.pick("Tasks", "Tâches", "Tareas"))
                        .font(font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular))
                        .color(palette.muted_foreground),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if common::switch(ui, &mut enabled, &cal.name, true).changed() {
                    toggles.push((cal.href.clone(), enabled));
                }
            });
        });
    }
    for (href, enabled) in toggles {
        app.caldav_set_calendar_enabled(&href, enabled);
    }

    let mut sync_now = false;
    let mut disconnect = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_8;
        let sync_label = if status.syncing {
            lang.pick(
                "Syncing\u{2026}",
                "Synchronisation\u{2026}",
                "Sincronizando\u{2026}",
            )
        } else {
            lang.pick("Sync now", "Synchroniser", "Sincronizar")
        };
        sync_now = Btn::new(sync_label)
            .variant(Variant::Secondary)
            .size(Size::Sm)
            .enabled(!status.syncing)
            .show(ui)
            .clicked();
        disconnect = Btn::new(lang.pick("Disconnect", "Déconnecter", "Desconectar"))
            .variant(Variant::Ghost)
            .size(Size::Sm)
            .show(ui)
            .clicked();
    });
    if sync_now {
        app.caldav_sync_now();
    }
    if disconnect {
        view.clear_password();
        app.caldav_disconnect();
    }

    if let Some(error) = &status.error {
        alert(ui, error);
    }
}

fn dot_color(name: &str, dark: bool, palette: &Palette) -> Color32 {
    match name {
        "red" => {
            if dark {
                Color32::from_rgb(248, 113, 113)
            } else {
                Color32::from_rgb(220, 68, 55)
            }
        }
        "orange" => Color32::from_rgb(237, 137, 54),
        "yellow" => Color32::from_rgb(234, 179, 8),
        "green" => Color32::from_rgb(66, 165, 96),
        "purple" => Color32::from_rgb(139, 92, 246),
        "brown" => Color32::from_rgb(161, 116, 84),
        "gray" => palette.muted_foreground,
        _ => Color32::from_rgb(59, 130, 246),
    }
}

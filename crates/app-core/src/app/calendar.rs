//! Calendar `.ics` import and two-way CalDAV sync actions on [`App`].

use std::path::Path;

use zeroize::Zeroizing;

use super::App;
use crate::caldav::CalDavStatus;
use crate::calendar_import::{CalendarImportSummary, import_ics_into, import_notice_message};
use crate::{AppError, Notice, NoticeKind};

impl App {
    /// Import events from the `.ics` file at `path` into `calendar_id` (or the
    /// matching/default calendar when `None`), showing one concise notice.
    pub fn import_calendar_ics(
        &mut self,
        path: &Path,
        calendar_id: Option<&str>,
    ) -> Result<CalendarImportSummary, AppError> {
        let lang = self.lang();
        let Some(workspace) = self.workspace.clone() else {
            let error = AppError::new(
                "no_workspace",
                lang.pick(
                    "Open a workspace before importing a calendar.",
                    "Ouvrez un espace de travail avant d'importer un calendrier.",
                    "Abre un espacio de trabajo antes de importar un calendario.",
                ),
            );
            self.put_notice(Notice {
                title: lang
                    .pick(
                        "Import failed",
                        "Importation échouée",
                        "Importación fallida",
                    )
                    .to_owned(),
                message: error.message.clone(),
                remove_recent: None,
                create_note: None,
                settings_page: None,
                kind: NoticeKind::Problem,
                stays: true,
            });
            return Err(error);
        };

        let time_zone = self.system.time_zone();
        match import_ics_into(workspace.engine(), path, calendar_id, &time_zone, lang) {
            Ok(summary) => {
                self.put_notice(Notice {
                    title: lang
                        .pick(
                            "Calendar imported",
                            "Calendrier importé",
                            "Calendario importado",
                        )
                        .to_owned(),
                    message: import_notice_message(&summary, lang),
                    remove_recent: None,
                    create_note: None,
                    settings_page: None,
                    kind: NoticeKind::Done,
                    stays: false,
                });
                Ok(summary)
            }
            Err(error) => {
                self.put_notice(Notice {
                    title: lang
                        .pick(
                            "Import failed",
                            "Importation échouée",
                            "Importación fallida",
                        )
                        .to_owned(),
                    message: error.message.clone(),
                    remove_recent: None,
                    create_note: None,
                    settings_page: None,
                    kind: NoticeKind::Problem,
                    stays: true,
                });
                Err(error)
            }
        }
    }

    /// Current CalDAV account and sync status.
    pub fn caldav_status(&self) -> CalDavStatus {
        self.session.caldav().status()
    }

    /// Connect to a CalDAV server asynchronously. The password is stored only
    /// in the operating system credential store after discovery succeeds.
    pub fn caldav_connect(&self, server_url: &str, username: &str, password: &str) {
        self.session.caldav().connect(
            server_url.to_owned(),
            username.to_owned(),
            Zeroizing::new(password.to_owned()),
        );
    }

    /// Enable or disable syncing for one discovered remote calendar.
    pub fn caldav_set_calendar_enabled(&self, href: &str, enabled: bool) {
        self.session.caldav().set_calendar_enabled(href, enabled);
    }

    /// Trigger an immediate two-way CalDAV sync pass.
    pub fn caldav_sync_now(&self) {
        self.session.caldav().sync_now();
    }

    /// Disconnect the CalDAV account and remove its saved password.
    pub fn caldav_disconnect(&self) {
        self.session.caldav().disconnect();
    }
}

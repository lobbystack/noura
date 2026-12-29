//! Orbs' notifications, the count on the app's icon and Noura's menu in
//! the menu bar or tray, from the same Waiting for you list every screen
//! shows. `apps/desktop` calls these on each pass and draws the system's
//! parts; `app-core` decides what they say.

use super::App;
use crate::{
    OpenAs, WaitingItem, WaitingKind,
    ai::{
        home::RunRow,
        notices::{NoticeTarget, OnScreen, OrbNotice},
    },
};

/// The tray menu as `versions` showed it.
pub(super) struct TrayMenuSeen {
    versions: super::waiting::Versions,
    menu: TrayMenu,
}

/// Noura's menu in the menu bar or tray: Waiting for you, then the runs
/// under way with where each runs, then Open Noura and Stop all Orbs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayMenu {
    pub waiting: Vec<TrayEntry>,
    pub running: Vec<TrayEntry>,
}

/// One entry of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayEntry {
    /// What [`App::choose_in_tray`] takes back.
    pub id: String,
    pub label: String,
    /// Quiet text at its end: where a run runs.
    pub detail: Option<String>,
}

/// The menu's own entries.
pub const TRAY_OPEN: &str = "open";
pub const TRAY_STOP_ALL: &str = "stop-all";

/// The menu's headings and its own entries' labels (English defaults).
pub const TRAY_WAITING: &str = "Waiting for you";
pub const TRAY_RUNNING: &str = "Running";
pub const TRAY_OPEN_LABEL: &str = "Open Noura";
pub const TRAY_STOP_ALL_LABEL: &str = "Stop all Orbs";

/// Localized tray menu headings and entries.
pub fn tray_waiting_label(lang: crate::i18n::Lang) -> &'static str {
    lang.pick("Waiting for you", "En attente", "Esperando tu respuesta")
}

pub fn tray_running_label(lang: crate::i18n::Lang) -> &'static str {
    lang.pick("Running", "En cours", "En ejecución")
}

pub fn tray_open_label(lang: crate::i18n::Lang) -> &'static str {
    lang.pick("Open Noura", "Ouvrir Noura", "Abrir Noura")
}

pub fn tray_stop_all_label(lang: crate::i18n::Lang) -> &'static str {
    lang.pick(
        "Stop all Orbs",
        "Arrêter tous les Orbs",
        "Detener todos los Orbs",
    )
}

impl TrayMenu {
    /// Whether its item shows a dot: something waits for you.
    pub fn dot(&self) -> bool {
        !self.waiting.is_empty()
    }
}

/// What choosing an entry of the menu asks of the windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAnswer {
    /// Bring Noura forward: it opened what you chose.
    Forward,
    /// Nothing more.
    Stay,
}

impl App {
    /// Send the notifications that are due: one for each new item in
    /// Waiting for you and each run that ended with something to say,
    /// unless a window you work in already shows it. `focused` says a
    /// window of Noura has the keyboard. Takes away the notifications of
    /// items that no longer wait. Returns what it sent.
    pub fn send_orb_notices(&mut self, focused: bool) -> Vec<OrbNotice> {
        // Nothing new waits and no run ended while nothing changed.
        let versions = self.waiting_versions();
        if self.notices_seen == Some(versions) {
            return Vec::new();
        }
        self.notices_seen = Some(versions);
        let waiting = self.waiting();
        let active_page = self.active_tab().and_then(|tab| tab.page_id());
        let on_screen = OnScreen {
            waiting: if focused {
                self.session.ai.waiting_shown()
            } else {
                Vec::new()
            },
            runs: focused && active_page == Some(crate::rail::ORBS_PAGE),
            chats: focused && active_page == Some(crate::rail::CHAT_PAGE),
        };
        let (due, gone) = self.session.ai.due_notices(on_screen, &waiting);
        for key in gone {
            self.session.ai.withdraw_notice(&key);
        }
        for notice in &due {
            let chosen = self.session.ai.notice_chooser(notice.opens.clone());
            self.session.ai.notify(notice, chosen);
        }
        due
    }

    /// The notification you clicked since the last pass, if any.
    pub fn take_chosen_notice(&mut self) -> Option<NoticeTarget> {
        self.session.ai.take_chosen_notice()
    }

    /// Open what the notification `target` names: the approval sheet, the
    /// review sheet, or the run.
    pub fn open_notice(&mut self, target: &NoticeTarget) {
        match target {
            NoticeTarget::Waiting(item) => self.open_waiting(item),
            NoticeTarget::Run { orb, run } => self.open_ai_run(&orb.id, Some(run), false),
        }
    }

    /// Open `item` as its notification or its menu bar entry does. An
    /// item answered since opens the run it waited in.
    pub fn open_waiting(&mut self, item: &WaitingItem) {
        let page = crate::ai::orbs::page_for_orb(&item.orb.id);
        match &item.kind {
            WaitingKind::Approval { prompt, .. } => {
                self.open_page(page, OpenAs::Kept);
                if !self
                    .session
                    .ai
                    .open_approval_sheet(&prompt.run, &prompt.call)
                {
                    self.open_ai_run(&item.orb.id, item.run.as_ref(), false);
                }
            }
            WaitingKind::Review { .. } => {
                self.session.ai.undismiss_orb_review(&item.orb.id);
                let opened = crate::RunRef {
                    run: String::new(),
                    chat: String::new(),
                    title: String::new(),
                };
                self.open_ai_run(&item.orb.id, Some(&opened), false);
            }
            WaitingKind::Question { .. } => self.open_ai_run(&item.orb.id, item.run.as_ref(), true),
            WaitingKind::Limit { .. } => self.open_ai_run(&item.orb.id, item.run.as_ref(), false),
            WaitingKind::BrowserWait { .. } => {
                if let Some(run) = item.run_id() {
                    let _ = self.browser_take_over(run);
                }
                self.open_ai_run(&item.orb.id, item.run.as_ref(), false);
            }
            WaitingKind::Proposal { .. } => {
                self.open_page(page, OpenAs::Kept);
            }
        }
    }

    /// Noura's menu in the menu bar or tray, cached until `waiting_versions()` changes.
    pub fn orbs_tray_menu(&self) -> TrayMenu {
        let versions = self.waiting_versions();
        {
            let seen = self
                .tray_menu
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(seen) = seen.as_ref().filter(|seen| seen.versions == versions) {
                return seen.menu.clone();
            }
        }
        let lang = self.lang();
        let waiting = self
            .waiting()
            .iter()
            .map(|item| TrayEntry {
                id: item.id.clone(),
                label: item.line_in(lang),
                detail: None,
            })
            .collect();
        let running = self
            .session
            .ai
            .running_orbs()
            .unwrap_or_default()
            .iter()
            .map(|row: &RunRow| TrayEntry {
                id: format!("run:{}", row.id),
                label: row.title.clone(),
                detail: row
                    .location
                    .as_ref()
                    .map(|place| place.name(self.system.platform())),
            })
            .collect();
        let menu = TrayMenu { waiting, running };
        let mut seen = self
            .tray_menu
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *seen = Some(TrayMenuSeen {
            versions,
            menu: menu.clone(),
        });
        menu
    }

    /// Choose the entry `id` of the menu bar's or tray's menu: open the
    /// item or the run it names, bring Noura forward, or stop every Orb.
    pub fn choose_in_tray(&mut self, id: &str) -> TrayAnswer {
        if id == TRAY_STOP_ALL {
            if let Err(error) = self.stop_all_orbs() {
                self.show_notice("Orbs not stopped", error, None);
            }
            return TrayAnswer::Stay;
        }
        if let Some(run) = id.strip_prefix("run:") {
            let row = self
                .session
                .ai
                .running_orbs()
                .ok()
                .and_then(|running| running.into_iter().find(|row| row.id == run));
            if let Some(row) = row {
                let opened = crate::RunRef {
                    run: row.id.clone(),
                    chat: row.thread.clone(),
                    title: row.title.clone(),
                };
                self.open_ai_run(&row.orb, Some(&opened), false);
            }
            return TrayAnswer::Forward;
        }
        if let Some(item) = self.waiting().into_iter().find(|item| item.id == id) {
            self.open_waiting(&item);
        }
        TrayAnswer::Forward
    }

    /// The count on the app's icon: how many things wait for you.
    pub fn waiting_badge(&self) -> usize {
        self.waiting().len()
    }
}

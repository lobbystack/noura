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

/// Noura's menu in the menu bar or tray: what waits for you and the runs
/// under way, with where each runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayMenu {
    pub waiting: Vec<WaitingItem>,
    pub running: Vec<RunRow>,
}

impl TrayMenu {
    /// Whether its item shows a dot: something waits for you.
    pub fn dot(&self) -> bool {
        !self.waiting.is_empty()
    }
}

impl App {
    /// Send the notifications that are due: one for each new item in
    /// Waiting for you and each run that ended with something to say,
    /// unless a window you work in already shows it. `focused` says a
    /// window of Noura has the keyboard. Takes away the notifications of
    /// items that no longer wait. Returns what it sent.
    pub fn send_orb_notices(&mut self, focused: bool) -> Vec<OrbNotice> {
        let orbs_page = crate::plugins::page_id(crate::ai::orbs::ORB_PLUGIN, "ai");
        let on_screen = OnScreen {
            waiting: focused && self.session.ai.waiting_shown(),
            runs: focused
                && self
                    .active_tab()
                    .and_then(|tab| tab.page_id())
                    .is_some_and(|page| page == orbs_page),
        };
        let (due, gone) = self.session.ai.due_notices(on_screen);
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
        let page = crate::plugins::page_id(crate::ai::orbs::ORB_PLUGIN, "ai");
        match &item.kind {
            WaitingKind::Approval { prompt, .. } => {
                self.open_page(&page, OpenAs::Kept);
                if !self
                    .session
                    .ai
                    .open_approval_sheet(&prompt.run, &prompt.call)
                {
                    self.open_ai_run(&item.orb.id, item.run.as_ref(), false);
                }
            }
            WaitingKind::Review { .. } => {
                self.open_page(&page, OpenAs::Kept);
                // An Orb approved since needs no sheet.
                let _ = self.review_orb(&item.orb.id);
            }
            WaitingKind::Question { .. } => self.open_ai_run(&item.orb.id, item.run.as_ref(), true),
            WaitingKind::Limit { .. } => self.open_ai_run(&item.orb.id, item.run.as_ref(), false),
        }
    }

    /// Noura's menu in the menu bar or tray.
    pub fn orbs_tray_menu(&self) -> TrayMenu {
        TrayMenu {
            waiting: self.waiting(),
            running: self
                .session
                .ai
                .orbs_home()
                .map(|home| home.running)
                .unwrap_or_default(),
        }
    }

    /// The count on the app's icon: how many things wait for you.
    pub fn waiting_badge(&self) -> usize {
        self.waiting().len()
    }
}

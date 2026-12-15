//! The browser pane as a window reads it and acts on it: the newest
//! screencast frame, the page's address, who controls the browser, the
//! Orb's cursor and any sign-in or payment wait, plus Take over, Done,
//! input and Open larger.

use super::App;
use crate::{
    AppError,
    ai::browser_pane::{BrowserPane, PaneInput},
};

impl App {
    /// Serve browser panes from `controller` from now on, for tests.
    #[cfg(all(
        feature = "test-hooks",
        not(any(target_os = "ios", target_os = "android"))
    ))]
    pub fn set_browser_pane_controller(
        &mut self,
        controller: std::sync::Arc<dyn crate::PaneController>,
    ) {
        self.session.ai.set_pane_controller(controller);
    }

    /// The browser pane of the run `run`, or none while the run hasn't
    /// used its browser.
    pub fn browser_pane(&self, run: &str) -> Option<BrowserPane> {
        let session = self.session.ai.pane(run)?;
        let snapshot = session.snapshot();
        let wait = self.session.ai.browser_wait_for(run).map(|wait| {
            crate::ai::browser_pane::BrowserWait {
                host: wait.site.clone(),
                pays: wait.pays,
            }
        });
        let orb = self.session.ai.orb_badge(run);
        Some(BrowserPane {
            run: run.to_owned(),
            orb: orb.id,
            orb_name: orb.name,
            orb_avatar: orb.avatar,
            address: snapshot.address,
            control: snapshot.control,
            frame: snapshot.frame,
            cursor: snapshot.cursor,
            wait,
        })
    }

    /// Give you the browser of the run `run`: clicks, scrolls and keys in
    /// its pane reach the page, and the Orb's browser calls wait until
    /// [`App::browser_done`].
    pub fn browser_take_over(&mut self, run: &str) -> Result<(), AppError> {
        let Some(session) = self.session.ai.pane(run) else {
            return Err(AppError::new(
                "browser_pane_missing",
                "This run has no browser to take over.",
            ));
        };
        session
            .take_over()
            .map_err(|message| AppError::new("browser_takeover_failed", message))
    }

    /// Hand the browser of the run `run` back to the Orb, as Done does. A
    /// sign-in or payment wait it held ends, and the run goes on.
    pub fn browser_done(&mut self, run: &str) {
        if let Some(session) = self.session.ai.pane(run) {
            session.done();
        }
        self.session.ai.finish_browser_wait(run);
    }

    /// Send input from the run `run`'s pane to its browser while you have
    /// control.
    pub fn browser_input(&mut self, run: &str, input: &PaneInput) -> Result<(), AppError> {
        let Some(session) = self.session.ai.pane(run) else {
            return Err(AppError::new(
                "browser_pane_missing",
                "This run has no browser.",
            ));
        };
        session
            .input(input.clone())
            .map_err(|message| AppError::new("browser_input_failed", message))
    }

    /// Whether the run `run`'s browser pane is open in its own, larger
    /// tab.
    pub fn browser_pane_larger(&self, run: &str) -> bool {
        self.active_tab().is_some_and(|tab| {
            matches!(
                tab.content(),
                crate::TabContent::Page { page_id, .. }
                    if page_id == &crate::browser_pane_page_id(run)
            )
        })
    }

    /// Open the browser pane of the run `run` in its own tab at full
    /// size, or go to its tab when one is open.
    pub fn open_browser_pane_larger(&mut self, run: &str) {
        let page_id = crate::browser_pane_page_id(run);
        if let Some(tab) = self.tabs().iter().find(|tab| {
            matches!(
                tab.content(),
                crate::TabContent::Page { page_id: id, .. } if id == &page_id
            )
        }) {
            self.activate_tab(tab.id());
            return;
        }
        let content = crate::TabContent::Page {
            page_id,
            title: "Browser".to_owned(),
        };
        self.tabs.open_in_new_tab(content);
        self.tabs_changed(true);
    }
}

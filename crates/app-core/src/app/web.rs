//! Web search in Settings: one switch, on until you turn it off.

use super::App;
use crate::{AppError, WebSearchRow};

impl App {
    /// Whether web search is on.
    pub fn web_search(&self) -> WebSearchRow {
        self.session.ai.web_row()
    }

    /// Why Noura can't read its web search settings on this computer, if
    /// it can't.
    pub fn web_search_problem(&self) -> Option<String> {
        self.session.ai.web_problem()
    }

    /// Turn web search on or off, on this device.
    pub fn set_web_search(&mut self, enabled: bool) -> Result<(), AppError> {
        let set = self.session.ai.set_web_search(enabled);
        self.ai_changed();
        set
    }

    /// Search the web and read pages through `client` from the next call
    /// on. Noura uses the live web until a client sets another, as tests
    /// do with a fake.
    #[cfg(feature = "test-hooks")]
    pub fn set_web_client(&mut self, client: std::sync::Arc<dyn local_core::WebClient>) {
        self.session.ai.set_web_client(client);
    }

    /// Run Orbs' commands with `host` from now on, as a test's fake
    /// sandbox, probe or proxy.
    #[cfg(all(
        feature = "test-hooks",
        not(any(target_os = "ios", target_os = "android"))
    ))]
    pub fn set_command_host(&mut self, host: crate::CommandHost) {
        self.session.ai.set_command_host(host);
    }

    /// Give Orbs' browsers from `host` from now on: a Chrome of the
    /// test's own, or a fake.
    #[cfg(all(
        feature = "test-hooks",
        not(any(target_os = "ios", target_os = "android"))
    ))]
    pub fn set_browser_host(&mut self, host: crate::BrowserHost) {
        self.session.ai.set_browser_host(host);
    }
}

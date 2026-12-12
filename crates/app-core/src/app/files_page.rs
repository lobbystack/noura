//! The Files page, which shows the file tree in the sidebar.

use super::App;
use crate::{PluginFrame, rail::FILES_PAGE};

impl App {
    /// Whether the sidebar shows the file tree: always on the Files page,
    /// for a file's tab and with no tab open, and on another page when the
    /// Files in every sidebar setting is on or the page has no sidebar of
    /// its own in `frame`.
    pub fn sidebar_shows_files(&self, frame: &PluginFrame) -> bool {
        let page = self.current_page();
        if page == FILES_PAGE || self.preferences().files_in_every_sidebar {
            return true;
        }
        let own = frame.sidebar(page).is_some_and(|view| {
            view.as_ref()
                .map_or(true, |view| !view.root().children.is_empty())
        });
        !own
    }
}

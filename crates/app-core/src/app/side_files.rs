//! The side panel's file list, for the window to draw.

use super::App;
use crate::SideFileRow;

impl App {
    /// The rows of the side panel's file list: the workspace's files with
    /// the side panel's open folders, or the files whose name or path
    /// holds the filter.
    pub fn side_files(&mut self) -> &[SideFileRow] {
        self.side_files.rows(self.tree.as_ref())
    }

    /// What the side panel's file list is filtered by.
    pub fn side_files_filter(&self) -> &str {
        self.side_files.filter()
    }

    /// Filter the side panel's file list by `filter`, ignoring case.
    pub fn set_side_files_filter(&mut self, filter: &str) {
        self.side_files.set_filter(filter);
    }

    /// Open or close `folder` in the side panel's file list.
    pub fn toggle_side_folder(&mut self, folder: &str) {
        self.side_files.toggle(folder);
    }
}

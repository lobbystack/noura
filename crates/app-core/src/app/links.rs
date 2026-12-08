//! Following the links in a note: a click, a Cmd-click or a key on a link
//! opens what it leads to.

use super::{App, Notice, NoticeKind};
use crate::{
    LinkedNote, OpenAs, TabId,
    links::{is_external_link, link_path, new_note_path, web_address},
    pdf::{is_pdf, page_in_link},
};

impl App {
    /// Follow the link to `target` in the note in `tab`, as a click on it
    /// does. A workspace file opens the way the file tree opens it, as
    /// `how` says, and a PDF opens at the page its `#page=` fragment
    /// names: page 1 for none or an invalid page, the last page for one
    /// past the end. An `http`, `https` or `www.` address opens in the
    /// browser, and an address with any other scheme does nothing. A link
    /// to a file the workspace doesn't hold says so, and when it names a
    /// Markdown note the notice offers to create it, as
    /// [`Self::create_linked_note`] does. A `#heading` or `#^block` part
    /// is ignored. Following a link writes nothing.
    pub fn follow_note_link(&mut self, tab: TabId, target: &str, how: OpenAs) {
        let target = target.trim();
        if let Some(url) = web_address(target) {
            self.open_link(&url);
            return;
        }
        if is_external_link(target) {
            tracing::debug!("a link with a scheme Noura doesn't open was not followed");
            return;
        }
        let Some(links) = self.note_links(tab) else {
            return;
        };
        let path = link_path(target);
        // A fragment alone leads to a heading or block of the note itself.
        if path.is_empty() {
            return;
        }
        match links.resolve(target) {
            Some(found) if is_pdf(&found) => self.open_pdf_page(&found, page_in_link(target), how),
            Some(found) => self.open_file(&found, how),
            None => {
                let create_note = new_note_path(links.source(), target)
                    .map(|relative_path| LinkedNote { relative_path, how });
                self.show_problem(Notice {
                    title: "Couldn't open the link".to_owned(),
                    message: format!("\u{201c}{path}\u{201d} isn't in this workspace yet."),
                    remove_recent: None,
                    create_note,
                    kind: NoticeKind::Problem,
                });
            }
        }
    }

    /// Create the note the notice offers, as its Create button does, and
    /// open it as following the link would have: the link leads to it
    /// from then on. A bare title goes in the linking note's folder, and a
    /// path from the top of the workspace, with any folders it needs. The
    /// note is on disk before it opens. A file another app put at its path
    /// meanwhile stays, and the notice says the name is taken.
    pub fn create_linked_note(&mut self) {
        let Some(note) = self
            .notice
            .as_ref()
            .and_then(|notice| notice.create_note.clone())
        else {
            return;
        };
        self.dismiss_notice();
        let Some(workspace) = &self.workspace else {
            return;
        };
        match workspace.create_note_at(&note.relative_path) {
            Ok(path) => {
                self.refresh_tree(None);
                self.open_file(&path, note.how);
            }
            Err(error) => self.show_notice("Couldn't create the note", error, None),
        }
    }
}

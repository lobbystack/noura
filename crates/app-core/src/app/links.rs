//! Following the links in a note: a click, a Cmd-click or a key on a link
//! opens what it leads to.

use std::ops::Range;

use super::{App, Notice, NoticeKind};
use crate::{
    LinkedNote, OpenAs, TabId,
    files::is_markdown,
    links::{is_external_link, link_fragment, link_path, new_note_path, web_address},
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
    /// [`Self::create_linked_note`] does.
    ///
    /// A note opens at the heading or block a `#heading`, `#A#B`, `#^id`
    /// or `^id` part names, as
    /// [`workspace_format::links::fragment_range`] finds it in the text
    /// the note's editor shows, unsaved edits included. A link with only
    /// that part, as `[[#Beds]]`, leads there in the note in `tab`. A part
    /// that names nothing opens the note at the top, and does nothing in
    /// the note itself. Following a link writes nothing.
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
        let fragment = link_fragment(target);
        // A fragment alone leads to a heading or block of the note itself.
        if workspace_format::links::link_path(target).is_empty() {
            if let Some(range) = fragment.and_then(|fragment| self.fragment_in_note(tab, fragment))
            {
                self.reveal_in_note(tab, range);
            }
            return;
        }
        let path = link_path(target);
        match links.resolve(target) {
            Some(found) if is_pdf(&found) => self.open_pdf_page(&found, page_in_link(target), how),
            Some(found) => match fragment.filter(|_| is_markdown(&found)) {
                Some(fragment) => {
                    let Some(opened) = self.open_file_tab(&found, how) else {
                        return;
                    };
                    if let Some(range) = self.fragment_in_note(opened, fragment) {
                        self.reveal_in_note(opened, range);
                    }
                }
                None => self.open_file(&found, how),
            },
            None => {
                let create_note = new_note_path(links.source(), target)
                    .map(|relative_path| LinkedNote { relative_path, how });
                self.show_problem(Notice {
                    title: "Couldn't open the link".to_owned(),
                    message: format!("\u{201c}{path}\u{201d} isn't in this workspace yet."),
                    remove_recent: None,
                    create_note,
                    kind: NoticeKind::Problem,
                    stays: true,
                });
            }
        }
    }

    /// The bytes of the heading or block `fragment` names in the note open
    /// in `tab`, in the file's whole text as its editor has it now, as
    /// [`Self::reveal_in_note`] takes them. `None` when it names nothing
    /// there, or the tab shows no note.
    fn fragment_in_note(&self, tab: TabId, fragment: &str) -> Option<Range<usize>> {
        let session = self.notes.sessions.get(&tab)?;
        workspace_format::links::fragment_range(&session.whole_text(), fragment)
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
                self.show_own_change(&[crate::files::TreeEdit::Added(
                    &path,
                    crate::EntryKind::File,
                )]);
                self.open_file(&path, note.how);
            }
            Err(error) => self.show_notice("Couldn't create the note", error, None),
        }
    }
}

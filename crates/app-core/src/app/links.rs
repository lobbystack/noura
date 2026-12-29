//! Following the links in a note: a click, a Cmd-click or a key on a link
//! opens what it leads to.

use std::ops::Range;

use super::{App, Notice, NoticeKind};
use crate::{
    LinkedNote, NoteLinks, OpenAs, PluginPlace, TabId,
    files::is_markdown,
    links::{is_external_link, link_fragment, link_path, new_note_path, web_address},
    pdf::{is_pdf, page_in_link},
    plugins::ViewAt,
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
    /// that names nothing opens the note at the top (when linking to another
    /// note) and shows a notice saying the section wasn't found. Following a
    /// link writes nothing.
    pub fn follow_note_link(&mut self, tab: TabId, target: &str, how: OpenAs) {
        let target = target.trim();
        if self.follow_address(target) {
            return;
        }
        let Some(links) = self.note_links(tab) else {
            return;
        };
        // A fragment alone leads to a heading or block of the note itself.
        if workspace_format::links::link_path(target).is_empty() {
            if let Some(fragment) = link_fragment(target) {
                match self.fragment_in_note(tab, fragment) {
                    Some(range) => self.reveal_in_note(tab, range),
                    None => self.show_missing_fragment(fragment),
                }
            }
            return;
        }
        self.follow_file_link(&links, target, how);
    }

    /// Follow the link to `target` in the text of the note at `path`, which
    /// another note embeds, as [`Self::follow_note_link`] does from the
    /// note itself. A link with only a `#heading` or `#^id` part opens the
    /// note there.
    pub fn follow_embedded_link(&mut self, path: &str, target: &str, how: OpenAs) {
        let target = target.trim();
        if self.follow_address(target) {
            return;
        }
        if workspace_format::links::link_path(target).is_empty() {
            if link_fragment(target).is_some() {
                self.open_link_target(path, target, how);
            }
            return;
        }
        if let Some(links) = self.links_from(path) {
            self.follow_file_link(&links, target, how);
        }
    }

    /// Whether `target` is an address rather than a file: one the browser
    /// opens does, and any other scheme does nothing.
    fn follow_address(&mut self, target: &str) -> bool {
        if let Some(url) = web_address(target) {
            self.open_link(&url);
            return true;
        }
        let external = is_external_link(target);
        if external {
            tracing::debug!("a link with a scheme Noura doesn't open was not followed");
        }
        external
    }

    /// What the links in the text a plugin draws in the node `node` at
    /// `place` lead to: from the file the plugin said the text comes from,
    /// or from the top of the workspace. In a properties panel they start
    /// at the object's own file.
    pub fn plugin_links(&self, place: &PluginPlace, node: &str) -> Option<NoteLinks> {
        let at = match place {
            PluginPlace::Page(page_id) => ViewAt::Page(page_id),
            PluginPlace::Sidebar(page_id) => ViewAt::Sidebar(page_id),
            PluginPlace::Settings(section_id) => ViewAt::Settings(section_id),
            PluginPlace::Inbox { plugin, section } => ViewAt::Inbox { plugin, section },
            PluginPlace::Panel(tab) => return self.note_links(*tab),
        };
        let source = self.session.plugins().link_source(at, node);
        self.links_from(source.as_deref().unwrap_or_default())
    }

    /// Follow the link to `target` in the text a plugin draws in the node
    /// `node` at `place`, as [`Self::follow_note_link`] does for a note.
    /// A link that names only a heading leads nowhere, for the text shows
    /// none. Returns a web address you should see first, as
    /// [`Self::open_plugin_link`] does.
    #[must_use = "an address it returns opens once you confirm it"]
    pub fn follow_plugin_link(
        &mut self,
        place: &PluginPlace,
        node: &str,
        target: &str,
        how: OpenAs,
    ) -> Option<String> {
        let target = target.trim();
        if let Some(url) = web_address(target) {
            return self.open_plugin_link(place, &url);
        }
        if is_external_link(target) || workspace_format::links::link_path(target).is_empty() {
            return None;
        }
        if let Some(links) = self.plugin_links(place, node) {
            self.follow_file_link(&links, target, how);
        }
        None
    }

    /// Open the file `target`, which names one, leads to among `links`, or
    /// say that the workspace has none.
    pub(crate) fn follow_file_link(&mut self, links: &NoteLinks, target: &str, how: OpenAs) {
        match links.resolve(target) {
            Some(found) => self.open_link_target(&found, target, how),
            None => {
                let path = link_path(target);
                let create_note = new_note_path(links.source(), target)
                    .map(|relative_path| LinkedNote { relative_path, how });
                self.show_problem(Notice {
                    title: "Couldn't open the link".to_owned(),
                    message: format!("\u{201c}{path}\u{201d} isn't in this workspace yet."),
                    remove_recent: None,
                    create_note,
                    settings_page: None,
                    kind: NoticeKind::Problem,
                    stays: true,
                });
            }
        }
    }

    /// Open the file at `path`, at the page, heading or block `target`, a
    /// link to it, names.
    fn open_link_target(&mut self, path: &str, target: &str, how: OpenAs) {
        if is_pdf(path) {
            self.open_pdf_page(path, page_in_link(target), how);
            return;
        }
        let Some(fragment) = link_fragment(target).filter(|_| is_markdown(path)) else {
            self.open_file(path, how);
            return;
        };
        let Some(opened) = self.open_file_tab(path, how) else {
            return;
        };
        match self.fragment_in_note(opened, fragment) {
            Some(range) => self.reveal_in_note(opened, range),
            None => self.show_missing_fragment(fragment),
        }
    }

    /// Tell the user when a link's heading or block fragment wasn't found in
    /// the target note.
    fn show_missing_fragment(&mut self, fragment: &str) {
        self.show_problem(Notice {
            title: "Section not found".to_owned(),
            message: format!("\u{201c}{fragment}\u{201d} isn't in this note, so check the link."),
            remove_recent: None,
            create_note: None,
            settings_page: None,
            kind: NoticeKind::Problem,
            stays: true,
        });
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

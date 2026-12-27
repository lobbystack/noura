//! Undoing what you did in the window: a box you checked in a plugin's
//! page or Inbox section, such as a task you marked done, or a file you
//! moved to the trash. The window says so in a notice with Undo, and ⌘Z
//! undoes it too while you're on the page where you did it. The last one
//! goes first.

use local_core::KeptFile;
use plugin_host::{Check, Event, ViewKind, ViewNode};

use super::{App, PluginPlace};
use crate::{
    AppError,
    files::{EntryKind, TreeEdit},
    plugins::{NotUndone, Written},
};

/// How many actions a window keeps to undo. Each trashed file stays open.
const MOST_KEPT: usize = 20;

/// Something you did that a window can undo.
#[derive(Debug)]
pub(crate) enum Undoable {
    Checked(Ticked),
    Trashed(Trashed),
}

/// A box you checked, and what the plugin wrote for it.
#[derive(Debug)]
pub(crate) struct Ticked {
    place: PluginPlace,
    item: String,
    title: String,
    written: Vec<Written>,
}

/// A file you moved to the trash.
#[derive(Debug)]
pub(crate) struct Trashed {
    file: KeptFile,
    /// The page that showed once it left.
    page: String,
    /// You did it in the file tree, so its row becomes current again.
    in_tree: bool,
}

/// The label of the item `id` in the tree of `node`.
fn label<'a>(node: &'a ViewNode, id: &str) -> Option<&'a str> {
    match &node.kind {
        ViewKind::Item { label, .. } if node.id == id => Some(label),
        _ => node.children.iter().find_map(|child| label(child, id)),
    }
}

impl App {
    /// Remember the box `event` checks at `place`, by the name it shows
    /// now, until its plugin answers.
    pub(super) fn note_tick(&mut self, place: &PluginPlace, event: &Event) {
        let Event::Checked(Check { item, checked, .. }) = event else {
            return;
        };
        // Clearing the box takes back the check itself.
        if !checked {
            self.forget_tick(place, item);
            return;
        }
        let frame = self.plugin_frame();
        let view = match place {
            PluginPlace::Page(page) => frame.page(page),
            PluginPlace::Inbox { plugin, section } => frame.inbox_section(plugin, section),
            _ => return,
        };
        let Some(title) = view
            .and_then(|view| view.as_ref().ok())
            .and_then(|view| label(view.root(), item))
        else {
            return;
        };
        self.checking.push(Ticked {
            place: place.clone(),
            item: item.clone(),
            title: title.to_owned(),
            written: Vec::new(),
        });
    }

    /// The plugin answered the check of `item` and wrote `written`: say so,
    /// and offer to undo it.
    pub(super) fn show_tick(&mut self, item: &str, written: Vec<Written>) {
        let Some(at) = self.checking.iter().position(|tick| tick.item == item) else {
            return;
        };
        let tick = Ticked {
            written,
            ..self.checking.remove(at)
        };
        if tick.written.is_empty() {
            return;
        }
        let title = &tick.title;
        self.show_done(
            &format!("Checked off \u{201c}{title}\u{201d}"),
            String::new(),
            false,
        );
        self.offer_undo(Undoable::Checked(tick));
    }

    /// `file` went to the trash, and the notice says so: offer to undo it.
    pub(super) fn offer_restore(&mut self, file: KeptFile, in_tree: bool) {
        let page = self.current_page().to_owned();
        self.offer_undo(Undoable::Trashed(Trashed {
            file,
            page,
            in_tree,
        }));
    }

    /// Offer to undo `done` in the notice that shows.
    fn offer_undo(&mut self, done: Undoable) {
        self.notice_undoes = true;
        if self.undoable.len() == MOST_KEPT {
            self.undoable.remove(0);
        }
        self.undoable.push(done);
    }

    /// Forget the check of `item` at `place`, and the notice that offers
    /// to undo it.
    fn forget_tick(&mut self, place: &PluginPlace, item: &str) {
        let of_item = |done: &Undoable| match done {
            Undoable::Checked(tick) => tick.place == *place && tick.item == item,
            Undoable::Trashed(_) => false,
        };
        if self.undoable.last().is_some_and(of_item) && self.notice_undoes {
            self.dismiss_notice();
        }
        self.undoable.retain(|done| !of_item(done));
    }

    /// Forget everything you did, as when another workspace opens.
    pub(super) fn forget_undoable(&mut self) {
        self.undoable.clear();
        self.checking.clear();
        if self.notice_undoes {
            self.dismiss_notice();
        }
    }

    /// Whether the notice that shows offers Undo, which
    /// [`Self::undo`] does.
    pub fn notice_undoes(&self) -> bool {
        self.notice_undoes && self.notice.is_some()
    }

    /// Whether ⌘Z, or Ctrl+Z, undoes the last thing you did: the page
    /// where you did it shows, with nothing over it.
    pub fn can_undo(&self) -> bool {
        let shows = self.active_tab().and_then(|tab| tab.page_id());
        self.layers().is_empty()
            && self.undoable.last().is_some_and(|done| match done {
                Undoable::Checked(tick) => match &tick.place {
                    PluginPlace::Page(page) => shows == Some(page),
                    PluginPlace::Inbox { .. } => shows == Some(crate::FILES_PAGE),
                    _ => false,
                },
                Undoable::Trashed(trashed) => self.current_page() == trashed.page,
            })
    }

    /// Undo the last box you checked or the last file you moved to the
    /// trash. What changed since, here or in another app, stays, and a
    /// notice says so.
    pub fn undo(&mut self) {
        if self.notice_undoes {
            self.dismiss_notice();
        }
        match self.undoable.pop() {
            Some(Undoable::Checked(tick)) => self.undo_check(tick),
            Some(Undoable::Trashed(trashed)) => self.restore(trashed),
            None => {}
        }
    }

    /// Put `trashed` back where it was, unless something took its place.
    fn restore(&mut self, trashed: Trashed) {
        let Some(workspace) = self.workspace.clone() else {
            return;
        };
        let path = trashed.file.relative_path().to_owned();
        let Err(error) = workspace.engine().restore_file(trashed.file) else {
            self.show_own_change(&[TreeEdit::Added(&path, EntryKind::File)]);
            if trashed.in_tree {
                self.select(&path);
            }
            return;
        };
        tracing::warn!(code = %error.code, "a file didn't come back from the trash");
        let message = match error.code.as_str() {
            "path_exists" => "Another file has its name now.",
            "object_exists" => "It's already back in the workspace.",
            _ => "The file is still in the trash.",
        };
        let error = AppError::new("not_undone", message);
        self.show_notice("Couldn't undo it", error, None);
    }

    /// Put back what the box you checked changed.
    fn undo_check(&mut self, tick: Ticked) {
        let Some(workspace) = self.workspace.clone() else {
            return;
        };
        let schemas = self.session.plugins().type_owners().0.schemas();
        let undone = tick
            .written
            .iter()
            .rev()
            .try_for_each(|written| written.undo(workspace.engine(), &schemas));
        self.check_notes_on_disk();
        self.show_own_change(&[]);
        let error = match undone {
            Ok(()) => return,
            Err(NotUndone::Changed) => AppError::new(
                "revision_conflict",
                "It changed since, so Noura left it as it is.",
            ),
            Err(NotUndone::Failed(code)) => {
                tracing::warn!(%code, "a check wasn't undone");
                AppError::new("not_undone", "Noura couldn't save the change. Try again.")
            }
        };
        self.show_notice("Couldn't undo it", error, None);
    }
}

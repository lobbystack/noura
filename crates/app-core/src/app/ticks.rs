//! Undoing a box you checked in a plugin's page or Inbox section, such as
//! a task you marked done. When the plugin's answer wrote to its objects,
//! the window says so in a notice with Undo, and ⌘Z undoes it too while
//! you're on the page. The last one goes first.

use plugin_host::{Check, Event, ViewKind, ViewNode};

use super::{App, PluginPlace};
use crate::{
    AppError,
    plugins::{NotUndone, Written},
};

/// How many checks a window keeps to undo.
const MOST_KEPT: usize = 50;

/// A box you checked, and what the plugin wrote for it.
#[derive(Debug, Clone)]
pub(crate) struct Ticked {
    place: PluginPlace,
    item: String,
    title: String,
    written: Vec<Written>,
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
        self.notice_undoes = true;
        if self.ticks.len() == MOST_KEPT {
            self.ticks.remove(0);
        }
        self.ticks.push(tick);
    }

    /// Forget the check of `item` at `place`, and the notice that offers
    /// to undo it.
    fn forget_tick(&mut self, place: &PluginPlace, item: &str) {
        let of_item = |tick: &Ticked| tick.place == *place && tick.item == item;
        if self.ticks.last().is_some_and(of_item) && self.notice_undoes {
            self.dismiss_notice();
        }
        self.ticks.retain(|tick| !of_item(tick));
    }

    /// Forget every check, as when another workspace opens.
    pub(super) fn forget_ticks(&mut self) {
        self.ticks.clear();
        self.checking.clear();
        if self.notice_undoes {
            self.dismiss_notice();
        }
    }

    /// Whether the notice that shows offers Undo, which
    /// [`Self::undo_tick`] does.
    pub fn notice_undoes(&self) -> bool {
        self.notice_undoes && self.notice.is_some()
    }

    /// Whether ⌘Z, or Ctrl+Z, undoes the last box you checked: the page
    /// where you did shows, with nothing over it.
    pub fn can_undo_tick(&self) -> bool {
        let shows = self.active_tab().and_then(|tab| tab.page_id());
        self.layers().is_empty()
            && self.ticks.last().is_some_and(|tick| match &tick.place {
                PluginPlace::Page(page) => shows == Some(page),
                PluginPlace::Inbox { .. } => shows == Some(crate::FILES_PAGE),
                _ => false,
            })
    }

    /// Put back what the last box you checked changed. A change made to it
    /// since, here or in another app, stays, and a notice says so.
    pub fn undo_tick(&mut self) {
        if self.notice_undoes {
            self.dismiss_notice();
        }
        let Some(tick) = self.ticks.pop() else {
            return;
        };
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

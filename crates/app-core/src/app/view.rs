//! Tabs, the rail, the sidebar's layout and the file tree's open folders:
//! what the window shows and how you move between it. Every refresh of
//! the tree runs through `App::replace_tree`, after Noura's own change, or
//! `App::poll_listing`, after another window's or the watch thread's.
//! Both make the tabs follow their files and save the open folders.

/// The badge shown on a rail icon for Chat or Orbs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailBadge {
    /// Items waiting for your action (orange badge with count).
    Waiting(u32),
    /// At least one conversation finished a turn unread (blue dot).
    Finished,
}

use std::{collections::HashMap, ops::Range, time::Instant};

use local_core::ChangeCounts;
use workspace_format::orb;

use super::{App, Change};
use crate::{
    AppError, DropSpot, FileTree, Layout, OpenAs, Page, Tab, TabId, TabPlace, TreeAction,
    error::Access,
    files::{file_name, remap, shown_name},
    layout::{side_panel_width, sidebar_width},
    notes::NoteSession,
    rail::FILES_PAGE,
    tabs::{ClosedTab, Followed, HistoryDirection, Restored, TabContent, Tabs},
    view_state::{StoredClosedTab, StoredPdfPlace, StoredSidePanel, StoredTab, StoredWindow},
    viewers::opens_in_tab,
    watch::Snapshot,
};

impl App {
    /// Show a file in a tab: its own tab when it has one, otherwise as
    /// `how` says. Notes, text and code files, PDFs and images open in a
    /// tab, and the record of a run opens the run's page in Chat or Orbs.
    /// Any other file goes to the system's default app.
    pub fn open_file(&mut self, relative_path: &str, how: OpenAs) {
        self.open_file_tab(relative_path, how);
    }

    /// Open the file at `relative_path` as [`Self::open_file`] does, and
    /// select and scroll to `range` in it when it shows in the editor,
    /// even when its tab was open already. `range` is bytes of the file's
    /// whole text, as [`Self::reveal_in_note`] takes it.
    pub fn open_file_at(&mut self, relative_path: &str, range: Range<usize>, how: OpenAs) {
        if let Some(tab) = self.open_file_tab(relative_path, how) {
            self.reveal_in_note(tab, range);
        }
    }

    /// [`Self::open_file`], returning the tab that shows the file.
    pub(super) fn open_file_tab(&mut self, relative_path: &str, how: OpenAs) -> Option<TabId> {
        let workspace = self.workspace.as_ref()?;
        match workspace.open_file(relative_path) {
            Ok(_) if !opens_in_tab(relative_path) => {
                self.open_with_system(relative_path);
                None
            }
            Ok(_) if self.open_run_record(relative_path) => None,
            Ok(file) => {
                self.save_leaving_note();
                let object_id = self
                    .tree
                    .as_ref()
                    .and_then(|tree| tree.followed_id(relative_path))
                    .map(str::to_owned);
                let content = TabContent::File { file, object_id };
                let tab = self.tabs.open(content, how);
                self.tabs_changed(true);
                Some(tab)
            }
            Err(error) => {
                self.couldnt_open(relative_path, error);
                None
            }
        }
    }

    /// Show the run whose record is at `relative_path` on the page of the
    /// plugin that runs it. False when the file is no run's record, or that
    /// plugin isn't on: the file then opens as it is.
    fn open_run_record(&mut self, relative_path: &str) -> bool {
        let Some(id) = file_name(relative_path)
            .strip_suffix(".md")
            .filter(|name| name.starts_with(orb::ORB_RUN_TYPE))
        else {
            return false;
        };
        let record = self
            .workspace
            .as_ref()
            .and_then(|workspace| workspace.engine().read_object(id).ok())
            .filter(|object| object.relative_path == relative_path)
            .and_then(|object| orb::read_orb_run(&object).ok());
        let Some(record) = record else {
            return false;
        };
        let page = crate::ai::orbs::page_for_orb(&record.orb_id);
        if self.rail.page(page).is_none() {
            return false;
        }
        let run = crate::RunRef {
            run: record.id,
            chat: record.chat_id,
            title: record.title.unwrap_or_default(),
        };
        self.open_ai_run(&record.orb_id, Some(&run), false);
        true
    }

    /// Say why the file at `relative_path` didn't open.
    fn couldnt_open(&mut self, relative_path: &str, error: AppError) {
        let title = format!(
            "Couldn't open \u{201c}{}\u{201d}",
            shown_name(
                relative_path.rsplit('/').next().unwrap_or(relative_path),
                crate::EntryKind::File
            )
        );
        self.show_notice(&title, error, None);
    }

    /// Add a page to the rail. Kernel pages such as the Inbox and plugin
    /// pages register here; registering a page again renames it. A saved
    /// tab that was waiting for the page opens in its place, and shows if
    /// it was the active tab and you haven't picked another since.
    pub fn register_page(&mut self, id: &str, title: &str) {
        self.rail.register(id, title);
        self.listeners.emit(Change::Rail);
        let mut renamed = self.tabs.rename_page(id, title);
        renamed |= self.side_tabs.rename_page(id, title);
        if renamed {
            self.tabs_changed(false);
        }
        let Some(page) = self.rail.page(id) else {
            return;
        };
        let content = TabContent::Page {
            page_id: page.id.clone(),
            title: page.title.clone(),
        };
        let registered = self.tabs.page_registered(content.clone());
        let side_registered = self.side_tabs.page_registered(content);
        if side_registered.is_some() && self.side_panel_waits {
            self.set_side_panel_shown(true);
        }
        if registered.is_some() || side_registered.is_some() {
            self.tabs_changed(registered == Some(true) || side_registered == Some(true));
        }
    }

    /// Take a page out of the rail, as when the plugin that added it stops,
    /// and close its tab. The page keeps its place in the rail's order for
    /// when it comes back.
    pub(crate) fn unregister_page(&mut self, id: &str) {
        if !self.rail.unregister(id) {
            return;
        }
        self.listeners.emit(Change::Rail);
        let showing = self.tabs.showing_page(id);
        let side_showing = self.side_tabs.showing_page(id);
        let was_active = self
            .tabs
            .active()
            .is_some_and(|tab| showing.contains(&tab.id()))
            || self
                .side_tabs
                .active()
                .is_some_and(|tab| side_showing.contains(&tab.id()));
        let mut closed = false;
        for tab in showing {
            closed |= self.tabs.close(tab);
        }
        for tab in side_showing {
            closed |= self.side_tabs.close(tab);
        }
        self.tabs.purge_page(id);
        self.side_tabs.purge_page(id);
        if closed {
            self.ensure_open_tab();
            self.tabs_changed(was_active);
        }
    }

    /// Show a rail page in its own tab, or open it as `how` says.
    pub fn open_page(&mut self, page_id: &str, how: OpenAs) {
        let Some(page) = self.rail.page(page_id) else {
            return;
        };
        let content = TabContent::Page {
            page_id: page.id.clone(),
            title: page.title.clone(),
        };
        self.save_leaving_note();
        self.tabs.open(content, how);
        self.tabs_changed(true);
    }

    /// Open a brand-new tab at the end of the tab bar showing the Files/Inbox
    /// overview, even when another Files tab is already open.
    pub fn new_tab(&mut self) {
        let Some(page) = self.rail.page(FILES_PAGE) else {
            return;
        };
        let content = TabContent::Page {
            page_id: page.id.clone(),
            title: page.title.clone(),
        };
        self.save_leaving_note();
        self.tabs.open_new_tab(content);
        self.tabs_changed(true);
    }

    /// Open a rail page from the tab bar's `+` menu: opens a fresh `Files`
    /// tab for Files, or adds/activates a kept tab for another page without
    /// replacing the current tab.
    pub fn open_page_in_new_tab(&mut self, page_id: &str) {
        if page_id == FILES_PAGE {
            self.new_tab();
            return;
        }
        let Some(page) = self.rail.page(page_id) else {
            return;
        };
        let content = TabContent::Page {
            page_id: page.id.clone(),
            title: page.title.clone(),
        };
        self.save_leaving_note();
        self.tabs.open_in_new_tab(content);
        self.tabs_changed(true);
    }

    /// Counts workspace file listings seen by this window.
    pub fn listing_version(&self) -> u64 {
        self.listing_seen
    }

    /// Every registered page in rail order, including pages hidden from the rail.
    pub fn all_pages(&self) -> Vec<&Page> {
        self.rail.ordered()
    }

    /// The rail's visible pages, top to bottom. Files is always shown.
    pub fn rail(&self) -> Vec<&Page> {
        self.rail
            .ordered()
            .into_iter()
            .filter(|page| self.is_rail_page_visible(&page.id))
            .collect()
    }

    /// Whether `page_id` is shown in the rail. Files is always visible.
    pub fn is_rail_page_visible(&self, page_id: &str) -> bool {
        page_id == FILES_PAGE || !self.hidden_rail_pages.iter().any(|id| id == page_id)
    }

    /// Show or hide `page_id` in the rail. Files stays visible so the rail
    /// is never empty.
    pub fn set_rail_page_visible(&mut self, page_id: &str, visible: bool) {
        if page_id == FILES_PAGE {
            return;
        }
        let changed = if visible {
            let before = self.hidden_rail_pages.len();
            self.hidden_rail_pages.retain(|id| id != page_id);
            self.hidden_rail_pages.len() != before
        } else if self.hidden_rail_pages.iter().any(|id| id == page_id) {
            false
        } else {
            self.hidden_rail_pages.push(page_id.to_owned());
            true
        };
        if changed {
            self.listeners.emit(Change::Rail);
            self.sync_workspace_ui();
        }
    }

    /// Whether the user has reordered the rail for the open workspace.
    pub fn has_custom_rail_order(&self) -> bool {
        self.rail.has_custom_order()
    }

    /// Reset the rail to its default order.
    pub fn reset_rail_order(&mut self) {
        if self.rail.reset_order() {
            self.listeners.emit(Change::Rail);
            self.sync_workspace_ui();
        }
    }

    /// The count the rail shows on the page `page_id`, when there is one:
    /// on Chat and on Orbs, how many things wait for you there. None for
    /// zero.
    pub fn rail_count(&self, page_id: &str) -> Option<u32> {
        u32::try_from(self.waiting_on(page_id))
            .ok()
            .filter(|count| *count > 0)
    }

    /// The badge the rail shows on the page `page_id`: an orange count when
    /// items wait for your action (always takes priority), or a blue dot
    /// when a chat or Orb finished a turn unread.
    pub fn rail_badge(&self, page_id: &str) -> Option<RailBadge> {
        if let Some(count) = self.rail_count(page_id) {
            return Some(RailBadge::Waiting(count));
        }
        if matches!(page_id, crate::rail::CHAT_PAGE | crate::rail::ORBS_PAGE)
            && self.session.ai.has_unread_finished(page_id)
        {
            return Some(RailBadge::Finished);
        }
        None
    }

    /// Put the page `page_id` at visible `index` in the rail, as dragging it
    /// does. The open workspace keeps the order on this device.
    pub fn move_page(&mut self, page_id: &str, index: usize) {
        let target_id = {
            let visible = self.rail();
            if visible.is_empty() {
                return;
            }
            visible.get(index).map(|page| page.id.clone())
        };
        let target = match target_id {
            Some(id) => self
                .rail
                .ordered()
                .iter()
                .position(|page| page.id == id)
                .unwrap_or(index),
            None => self.rail.ordered().len().saturating_sub(1),
        };
        if self.rail.move_page(page_id, target) {
            self.listeners.emit(Change::Rail);
            // The workspace's other windows show the same order.
            self.sync_workspace_ui();
        }
    }

    /// Move the page `page_id` up (`-1`) or down (`1`) the visible rail, as
    /// Alt-Up and Alt-Down do.
    pub fn move_page_by(&mut self, page_id: &str, offset: isize) {
        let Some(index) = self.rail().iter().position(|page| page.id == page_id) else {
            return;
        };
        if let Some(index) = index.checked_add_signed(offset) {
            self.move_page(page_id, index);
        }
    }

    /// The rail page the window shows: the active tab's page, or Files for
    /// a file's tab, whose sidebar is the file tree, and when no tab is
    /// open.
    pub fn current_page(&self) -> &str {
        self.tabs
            .active()
            .and_then(Tab::page_id)
            .unwrap_or(FILES_PAGE)
    }

    /// Show the tab `id`.
    pub fn activate_tab(&mut self, id: TabId) {
        if self.tabs.active().map(Tab::id) != Some(id) {
            self.save_leaving_note();
        }
        if self.tabs.activate(id) {
            self.tabs_changed(true);
        }
    }

    /// Whether the active tab can step backward through its visited pages or files.
    pub fn can_go_back(&self) -> bool {
        self.tabs.can_go_back()
    }

    /// Whether the active tab can step forward through its visited pages or files.
    pub fn can_go_forward(&self) -> bool {
        self.tabs.can_go_forward()
    }

    /// Navigate the active tab back one step in its history.
    pub fn go_back(&mut self) {
        self.navigate_history(HistoryDirection::Back);
    }

    /// Navigate the active tab forward one step in its history.
    pub fn go_forward(&mut self) {
        self.navigate_history(HistoryDirection::Forward);
    }

    fn navigate_history(&mut self, direction: HistoryDirection) {
        let can_navigate = match direction {
            HistoryDirection::Back => self.tabs.can_go_back(),
            HistoryDirection::Forward => self.tabs.can_go_forward(),
        };
        if !can_navigate {
            return;
        }
        self.save_leaving_note();
        while let Some(entry) = self.tabs.pop_history(direction) {
            let resolved = match entry.content {
                TabContent::File { file, .. } => {
                    if !opens_in_tab(&file.relative_path) {
                        continue;
                    }
                    let Some(workspace) = &self.workspace else {
                        return;
                    };
                    let Ok(opened) = workspace.open_file(&file.relative_path) else {
                        continue;
                    };
                    let object_id = self
                        .tree
                        .as_ref()
                        .and_then(|tree| tree.followed_id(&file.relative_path))
                        .map(str::to_owned);
                    TabContent::File {
                        file: opened,
                        object_id,
                    }
                }
                TabContent::Page { page_id, .. } => {
                    let Some(page) = self.rail.page(&page_id) else {
                        continue;
                    };
                    TabContent::Page {
                        page_id: page.id.clone(),
                        title: page.title.clone(),
                    }
                }
            };
            let dedupe = match &resolved {
                TabContent::File { .. } => true,
                TabContent::Page { page_id, .. } => page_id != FILES_PAGE,
            };
            if dedupe && let Some(other_id) = self.tabs.other_tab_showing(&resolved) {
                if self.tabs.activate(other_id) {
                    self.tabs_changed(true);
                } else {
                    self.listeners.emit(Change::Tabs);
                }
                return;
            }
            if self
                .tabs
                .navigate_active(resolved, entry.place, direction)
                .is_some()
            {
                self.tabs_changed(true);
                return;
            }
        }
        self.listeners.emit(Change::Tabs);
    }

    /// Where you were in a tab: the default for a tab that isn't open.
    #[cfg(feature = "test-hooks")]
    pub fn tab_place(&self, id: TabId) -> TabPlace {
        self.tabs
            .get(id)
            .or_else(|| self.side_tabs.get(id))
            .map(|tab| tab.place().clone())
            .unwrap_or_default()
    }

    /// Remember where you are in a tab, as its view reports it: the
    /// scroll position, and a position such as the editor's selection.
    pub fn set_tab_place(&mut self, id: TabId, place: TabPlace) {
        self.tabs.set_place(id, place.clone());
        self.side_tabs.set_place(id, place);
    }

    /// Keep a preview tab, so the next preview opens beside it. A
    /// double-click on the tab does this, and so does the first edit in
    /// the tab's view.
    pub fn keep_tab(&mut self, id: TabId) {
        if self.tabs.keep(id) {
            self.tabs_changed(false);
        }
    }

    /// Put the tab `id` at `index` among the tabs, or last when `index` is
    /// past the end, as dragging it does. The order comes back with the
    /// workspace, as the tabs do.
    pub fn move_tab(&mut self, id: TabId, index: usize) {
        if self.tabs.move_to(id, index) {
            self.tabs_changed(false);
        }
    }

    /// Close a tab. Closing the active tab shows the tab that takes its
    /// place; if closing the last main tab would leave an open workspace with
    /// no tabs, it falls back to Files (the Inbox overview), and closing Files
    /// when it is the only open tab does nothing. Side-panel tabs can still
    /// close down to zero. A note's tab saves first, and stays open while the
    /// save runs or after it failed, until [`App::unsaved_prompt`] gets an
    /// answer.
    pub fn close_tab(&mut self, id: TabId) {
        if self.tabs.list().len() == 1
            && self
                .tabs
                .get(id)
                .is_some_and(|tab| tab.page_id() == Some(FILES_PAGE))
        {
            return;
        }
        self.leave(super::notes::Leave::CloseTabs(vec![id]));
    }

    /// Ensure an open workspace always has at least one tab: if no main tab
    /// is open, open Files (the Inbox overview) as the default tab.
    pub(super) fn ensure_open_tab(&mut self) -> bool {
        if self.workspace.is_none() || !self.tabs.list().is_empty() {
            return false;
        }
        let Some(page) = self.rail.page(FILES_PAGE) else {
            return false;
        };
        let content = TabContent::Page {
            page_id: page.id.clone(),
            title: page.title.clone(),
        };
        self.tabs.open_default(content);
        true
    }

    /// Close a tab whose note, if any, is on disk.
    pub(super) fn close_tab_now(&mut self, id: TabId) {
        self.close_tab_inner(id, true);
    }

    /// Close a tab without ensuring a replacement Files tab, used when
    /// draining a window's tabs as it hides.
    pub(super) fn close_tab_draining(&mut self, id: TabId) {
        self.close_tab_inner(id, false);
    }

    fn close_tab_inner(&mut self, id: TabId, ensure_tab: bool) {
        if let (Some(bridge), Some(rid)) = (
            self.text_bridge(),
            self.notes.sessions.get(&id).and_then(|s| s.text_mode()),
        ) {
            bridge.close(rid);
        }
        let was_active = self.tabs.active().map(Tab::id) == Some(id);
        if self.tabs.get(id).is_some() {
            self.tabs.remember_closed(id);
            if self.tabs.close(id) {
                if ensure_tab {
                    self.ensure_open_tab();
                }
                self.tabs_changed(was_active);
            }
            return;
        }
        let side_was_active = self.side_tabs.active().map(Tab::id) == Some(id);
        if self.side_tabs.close(id) {
            self.tabs_changed(side_was_active);
        }
    }

    /// Reopen the tab you closed last, in its place among the tabs and
    /// where you were in it, as Cmd+Shift+T does in Safari, Chrome, VS Code
    /// and Obsidian. Each press goes one closed tab further back. A closed
    /// tab whose file or page is gone, or that is open again, is skipped,
    /// as VS Code skips it.
    pub fn reopen_closed_tab(&mut self) {
        let mut skipped = false;
        while let Some(closed) = self.tabs.take_closed() {
            let content = match (closed.tab.file, closed.tab.page) {
                (Some(path), None) => self.file_tab(&path, closed.tab.object_id.as_deref()),
                (None, Some(page_id)) => self.rail.page(&page_id).map(|page| TabContent::Page {
                    page_id: page.id.clone(),
                    title: page.title.clone(),
                }),
                _ => None,
            };
            match content {
                Some(content) if !self.tabs.is_open(&content) => {
                    self.save_leaving_note();
                    self.tabs.reopen(content, closed.index, closed.place);
                    self.tabs_changed(true);
                    return;
                }
                _ => skipped = true,
            }
        }
        if skipped {
            self.save_view();
        }
    }

    /// Whether Reopen closed tab has a tab to reopen.
    pub fn can_reopen_closed_tab(&self) -> bool {
        !self.tabs.closed().is_empty()
    }

    /// The tab for the file that was at `path`, with the stable ID
    /// `object_id`, where it is now: a managed note moved meanwhile shows
    /// at its new path. `None` when the file is gone or opens in no tab.
    fn file_tab(&self, path: &str, object_id: Option<&str>) -> Option<TabContent> {
        let workspace = self.workspace.as_ref()?;
        let tree = self.tree.as_ref()?;
        let path = tree.follow(path, object_id)?;
        if !opens_in_tab(&path) {
            return None;
        }
        let file = workspace.open_file(&path).ok()?;
        let object_id = tree.followed_id(&path).map(str::to_owned);
        Some(TabContent::File { file, object_id })
    }

    /// The layout this device remembers.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Show or hide the sidebar.
    pub fn toggle_sidebar(&mut self) {
        self.layout.sidebar_shown = !self.layout.sidebar_shown;
        self.layout_changed();
    }

    /// Show or hide the right side panel.
    pub fn toggle_side_panel(&mut self) {
        self.set_side_panel_shown(!self.layout.side_panel_shown);
    }

    /// Show or hide the right side panel explicitly.
    pub fn set_side_panel_shown(&mut self, shown: bool) {
        self.side_panel_waits = false;
        if self.layout.side_panel_shown != shown {
            self.layout.side_panel_shown = shown;
            self.listeners.emit(Change::Layout);
            self.save_view();
        }
    }

    /// Resize the right side panel within its bounds.
    pub fn set_side_panel_width(&mut self, width: f32) {
        if let Some(width) = side_panel_width(width)
            && width != self.layout.side_panel_width
        {
            self.layout.side_panel_width = width;
            self.layout_changed();
        }
    }

    /// Open a rail page in the right side panel and show the panel.
    pub fn open_page_in_side_panel(&mut self, page_id: &str) {
        let Some(page) = self.rail.page(page_id) else {
            return;
        };
        let content = TabContent::Page {
            page_id: page.id.clone(),
            title: page.title.clone(),
        };
        self.side_tabs.open(content, OpenAs::Kept);
        self.set_side_panel_shown(true);
        self.tabs_changed(true);
    }

    /// Open a workspace file in the right side panel and show the panel.
    pub fn open_file_in_side_panel(&mut self, relative_path: &str) {
        let Some(workspace) = &self.workspace else {
            return;
        };
        match workspace.open_file(relative_path) {
            Ok(_) if !opens_in_tab(relative_path) => self.open_with_system(relative_path),
            Ok(file) => {
                let object_id = self
                    .tree
                    .as_ref()
                    .and_then(|tree| tree.followed_id(relative_path))
                    .map(str::to_owned);
                let content = TabContent::File { file, object_id };
                self.side_tabs.open(content, OpenAs::Kept);
                self.set_side_panel_shown(true);
                self.tabs_changed(true);
            }
            Err(error) => self.couldnt_open(relative_path, error),
        }
    }

    /// Switch the active tab in the right side panel.
    pub fn activate_side_tab(&mut self, id: TabId) {
        if self.side_tabs.activate(id) {
            self.tabs_changed(true);
        }
    }

    /// Close a tab in the right side panel.
    pub fn close_side_tab(&mut self, id: TabId) {
        self.close_tab(id);
    }

    /// Open an existing main tab's content in the right side panel.
    pub fn open_tab_in_side_panel(&mut self, id: TabId) {
        let Some(content) = self.tabs.get(id).map(|tab| tab.content().clone()) else {
            return;
        };
        self.side_tabs.open(content, OpenAs::Kept);
        self.set_side_panel_shown(true);
        self.tabs_changed(true);
    }

    /// Move a side-panel tab into the main tab bar and close its side tab.
    pub fn move_side_tab_to_main(&mut self, id: TabId) {
        let Some(content) = self.side_tabs.get(id).map(|tab| tab.content().clone()) else {
            return;
        };
        self.save_leaving_note();
        self.tabs.open(content, OpenAs::Kept);
        self.close_tab(id);
        self.tabs_changed(true);
    }

    /// Resize the sidebar, within [`SIDEBAR_MIN_WIDTH`](crate::SIDEBAR_MIN_WIDTH)
    /// and [`SIDEBAR_MAX_WIDTH`](crate::SIDEBAR_MAX_WIDTH).
    pub fn set_sidebar_width(&mut self, width: f32) {
        if let Some(width) = sidebar_width(width)
            && width != self.layout.sidebar_width
        {
            self.layout.sidebar_width = width;
            self.layout_changed();
        }
    }

    /// This device's remembered inner window size, in logical points.
    pub fn window_size(&self) -> Option<[f32; 2]> {
        self.layout.window_size
    }

    /// Remember this device's inner window size in logical points, clamped to
    /// [`WINDOW_MIN_SIZE`](crate::WINDOW_MIN_SIZE)..=[`WINDOW_MAX_SIZE`](crate::WINDOW_MAX_SIZE).
    pub fn set_window_size(&mut self, width: f32, height: f32) {
        if let Some(size) = crate::layout::clamped_window_size(width, height)
            && self.layout.window_size != Some(size)
        {
            self.layout.window_size = Some(size);
            self.layout_changed();
        }
    }

    /// Whether you folded the sidebar section `key`.
    pub fn is_section_collapsed(&self, key: &str) -> bool {
        self.layout
            .collapsed_sections
            .iter()
            .any(|section| section == key)
    }

    /// Fold or unfold the sidebar section `key`.
    pub fn toggle_section(&mut self, key: &str) {
        let sections = &mut self.layout.collapsed_sections;
        match sections.iter().position(|section| section == key) {
            Some(index) => {
                sections.remove(index);
            }
            None => sections.push(key.to_owned()),
        }
        self.layout_changed();
    }

    pub(super) fn layout_changed(&mut self) {
        self.listeners.emit(Change::Layout);
        self.layouts.save(&self.layout);
    }

    /// Whether `relative_path` opens inside a Noura tab rather than the
    /// operating system's default app.
    pub fn opens_in_tab(&self, relative_path: &str) -> bool {
        opens_in_tab(relative_path)
    }

    /// A click on the tree's `row`: open a file as `how` says (or in the
    /// system's default app when Noura doesn't open its type in a tab), or
    /// open or close a folder.
    pub fn click_tree_row(&mut self, row: usize, how: OpenAs) {
        if let Some(TreeAction::OpenFile { relative_path }) =
            self.change_tree(|tree| tree.activate(row))
        {
            self.open_file(&relative_path, how);
        }
    }

    /// Start dragging the tree's row at `row`.
    pub fn start_tree_drag(&mut self, row: usize) {
        if let Some(tree) = &mut self.tree {
            tree.start_drag(row);
        }
    }

    /// The pointer is at `spot` at time `at` while a tree row is dragged.
    /// See [`FileTree::drag_over`]: a closed folder the pointer rests on
    /// opens, and the workspace remembers it open.
    pub fn drag_tree_over(&mut self, spot: DropSpot, at: Instant) {
        self.change_tree(|tree| {
            tree.drag_over(spot, at);
            Some(())
        });
    }

    /// Drop the dragged tree row, and move it when the drop landed
    /// somewhere it can go. Folders the drag opened close again unless
    /// they hold the drop.
    pub fn finish_tree_drag(&mut self) {
        if let Some(action) = self.change_tree(FileTree::finish_drag) {
            self.apply(action);
        }
    }

    /// Stop dragging the tree row without moving it, and close the folders
    /// the drag opened.
    pub fn cancel_tree_drag(&mut self) {
        self.change_tree(|tree| {
            tree.cancel_drag();
            Some(())
        });
    }

    /// Change the file tree, and save its open folders when they changed.
    pub(super) fn change_tree<R>(
        &mut self,
        change: impl FnOnce(&mut FileTree) -> Option<R>,
    ) -> Option<R> {
        let tree = self.tree.as_mut()?;
        let before = tree.expanded_folders();
        let result = change(tree);
        if tree.expanded_folders() != before {
            self.listeners.emit(Change::Tree);
            self.save_view();
        }
        result
    }

    /// Read the workspace folder again, every file included, and bring the
    /// tree and the tabs in line with it. A managed note's tab follows its
    /// stable ID, even when another file now sits at its old path; a tab
    /// whose file is gone, or moved without an ID to follow, closes unless
    /// its note has edits that aren't on disk. The
    /// watch thread does the same on its own after outside changes, and
    /// [`App::poll`] applies it; this does it now.
    pub fn rescan(&mut self) {
        let Some(workspace) = &self.workspace else {
            return;
        };
        // Every file, not only the ones the watcher reported: the plain
        // listing trusts the index for paths it already knows, so a file
        // that another app replaced would keep the old file's stable ID.
        if let Err(error) = workspace.engine().reconcile() {
            let error = AppError::from_core(error, workspace.root(), Access::ReadWorkspace);
            self.show_notice("Couldn't read the files", error, None);
            return;
        }
        self.refresh_tree();
    }

    /// Show the files listed again, as `snapshot` when the engine's change
    /// counts were `counts`: the tree keeps the old tree's open folders,
    /// current row and drag, the tabs follow their files into it, and the
    /// problems update. The other windows show the new tree too.
    pub(super) fn replace_tree(&mut self, listing: Result<(Snapshot, ChangeCounts), AppError>) {
        match listing {
            Ok((snapshot, counts)) => {
                let tree = FileTree::listed(&snapshot.entries, self.tree.as_ref());
                let problems = match &self.workspace {
                    Some(workspace) => self
                        .session
                        .problems_with_schemas(workspace.engine(), &snapshot.problems),
                    None => snapshot.problems.clone(),
                };
                self.listing_seen = self.session.publish_listing(
                    Some(self.key),
                    self.opening,
                    &tree,
                    &snapshot,
                    &problems,
                    counts,
                );
                if self.own_counts.is_some_and(|own| !counts.is_before(own)) {
                    self.own_counts = None;
                }
                self.show_tree(tree, &[]);
                self.set_problems(problems);
                self.set_recent(snapshot.recent, snapshot.gallery);
                self.reload_inbox_sections();
            }
            Err(error) => self.show_notice("Couldn't read the files", error, None),
        }
    }

    /// Show the files as another window or the watch thread listed them
    /// last, after the moves the windows made since this window's listing.
    pub(super) fn poll_listing(&mut self) -> bool {
        let Some(listing) = self.session.listing_since(self.listing_seen) else {
            return false;
        };
        self.listing_seen = listing.version;
        for (from, to) in &listing.moves {
            self.move_tabs(from, to);
            if let Some(rename) = &mut self.renaming
                && let Some(path) = remap(&rename.relative_path, from, to)
            {
                rename.relative_path = path;
            }
        }
        // This window's tree shows its own last change already. A listing
        // made before that change would take it away until the next one.
        if self
            .own_counts
            .is_some_and(|own| listing.counts.is_before(own))
        {
            return true;
        }
        self.own_counts = None;
        let moves: Vec<(&str, &str)> = listing
            .moves
            .iter()
            .map(|(from, to)| (from.as_str(), to.as_str()))
            .collect();
        self.show_tree(listing.tree, &moves);
        self.set_problems(listing.problems);
        self.set_recent(listing.recent, listing.gallery);
        self.reload_inbox_sections();
        // A row being renamed, or a folder waiting for the trash, that
        // another window or app took away stops waiting.
        let tree = self.tree.as_ref();
        let gone = |path: &str| {
            tree.is_none_or(|tree| !tree.is_folder(path) && tree.follow(path, None).is_none())
        };
        if self
            .renaming
            .as_ref()
            .is_some_and(|rename| gone(&rename.relative_path))
        {
            self.renaming = None;
        }
        if self
            .pending_trash
            .as_ref()
            .is_some_and(|(path, _)| gone(path))
        {
            self.pending_trash = None;
        }
        true
    }

    /// Show `tree`, keeping the old tree's open folders, current row and
    /// drag, which follow the items in `moves`, and let the tabs follow
    /// their files into it. Search ranks the files again when they
    /// changed. The watch thread may list files that look as they did, so
    /// only what changed is announced and saved.
    pub(super) fn show_tree(&mut self, mut tree: FileTree, moves: &[(&str, &str)]) {
        let (items_changed, shown_changed, folders_changed) = match &self.tree {
            Some(old) => {
                tree.carry_over(old, moves);
                (
                    !tree.lists_same_items(old),
                    tree.rows() != old.rows()
                        || tree.dragging() != old.dragging()
                        || tree.drop_target() != old.drop_target(),
                    tree.expanded_folders() != old.expanded_folders(),
                )
            }
            None => (true, true, true),
        };
        self.tree = Some(tree);
        if shown_changed {
            self.listeners.emit(Change::Tree);
        }
        if items_changed {
            self.rank_files();
        }
        self.follow_files();
        self.retry_unreadable_notes();
        self.check_listed_notes();
        self.check_viewers_on_disk();
        if folders_changed {
            self.save_view();
        }
    }

    /// Close the tabs of the item at `relative_path`, a file or a folder,
    /// and of everything inside it, as when it goes to the trash.
    pub(super) fn close_tabs_inside(&mut self, relative_path: &str) {
        let unsaved = self.unsaved_note_tabs();
        let followed = self.tabs.follow_files(&unsaved, |path, id| {
            remap(path, relative_path, relative_path)
                .is_none()
                .then(|| (path.to_owned(), id.map(str::to_owned)))
        });
        let side_followed = self.side_tabs.follow_files(&unsaved, |path, id| {
            remap(path, relative_path, relative_path)
                .is_none()
                .then(|| (path.to_owned(), id.map(str::to_owned)))
        });
        self.tabs_followed(followed);
        self.tabs_followed(side_followed);
    }

    /// The item at `from`, a file or a folder, moved to `to`: point its
    /// tabs, and the tabs of everything inside it, at the new path.
    pub(super) fn move_tabs(&mut self, from: &str, to: &str) {
        let unsaved = self.unsaved_note_tabs();
        let followed = self.tabs.follow_files(&unsaved, |path, id| {
            let path = remap(path, from, to).unwrap_or_else(|| path.to_owned());
            Some((path, id.map(str::to_owned)))
        });
        let side_followed = self.side_tabs.follow_files(&unsaved, |path, id| {
            let path = remap(path, from, to).unwrap_or_else(|| path.to_owned());
            Some((path, id.map(str::to_owned)))
        });
        self.tabs.move_closed(from, to);
        self.tabs_followed(followed);
        self.tabs_followed(side_followed);
    }

    /// Point each file tab at its file in the tree: a managed object's
    /// file by its stable ID, any other file by its path. Tabs whose file
    /// is gone close, except a note with edits that aren't on disk: it
    /// stays open at its path, so its save says the file is gone and
    /// closing it asks first. Such a note also keeps its tab when another
    /// tab now shows its file, until its edits are on disk.
    ///
    /// A tab keeps its stable ID while the file at its path holds none, as
    /// while another app rewrites the file in place and the watcher reads
    /// it half written. The tab then follows a move that lands before the
    /// ID is back, whether or not this window saw the file without it. A
    /// tab whose file shares its ID with another file holds no ID, and
    /// stays at its path.
    pub(super) fn follow_files(&mut self) {
        let unsaved_tabs = self.unsaved_note_tabs();
        let Some(tree) = &self.tree else {
            return;
        };
        let unsaved: Vec<&str> = self
            .notes
            .sessions
            .values()
            .filter(|session| session.is_unsaved())
            .map(NoteSession::relative_path)
            .collect();
        // Sync knows a file without an ID that a collaborator renamed.
        let engine = self.workspace.as_ref().map(|workspace| workspace.engine());
        let synced_move = |shown: &str| {
            let moved = engine?.synced_move(shown)?;
            tree.follow(&moved, None)
        };
        let followed = self.tabs.follow_files(&unsaved_tabs, |shown, id| {
            let Some(path) = tree.follow(shown, id).or_else(|| synced_move(shown)) else {
                return unsaved
                    .contains(&shown)
                    .then(|| (shown.to_owned(), id.map(str::to_owned)));
            };
            // A file read without its ID keeps the tab's, and one whose ID
            // another file shares leaves the tab none.
            let id = match tree.object_id(&path) {
                Some(_) => tree.followed_id(&path),
                None => id,
            };
            Some((path, id.map(str::to_owned)))
        });
        let side_followed = self.side_tabs.follow_files(&unsaved_tabs, |shown, id| {
            let Some(path) = tree.follow(shown, id).or_else(|| synced_move(shown)) else {
                return unsaved
                    .contains(&shown)
                    .then(|| (shown.to_owned(), id.map(str::to_owned)));
            };
            let id = match tree.object_id(&path) {
                Some(_) => tree.followed_id(&path),
                None => id,
            };
            Some((path, id.map(str::to_owned)))
        });
        self.tabs_followed(followed);
        self.tabs_followed(side_followed);
    }

    /// Announce what [`Tabs::follow_files`] changed. A tab that took the
    /// place of another tab showing its file reads the file again, since
    /// it may hold another file's text now, as when another program moved
    /// a note over it.
    fn tabs_followed(&mut self, followed: Followed) {
        let ensured = self.ensure_open_tab();
        if followed.changed || ensured {
            self.tabs_changed(followed.active_changed || ensured);
        }
        self.reread_notes(&followed.merged);
    }

    /// Announce a change to the tabs and save them. `document` says
    /// whether what the window shows changed too.
    pub(super) fn tabs_changed(&mut self, document: bool) {
        self.sync_notes();
        self.sync_viewers();
        self.listeners.emit(Change::Tabs);
        if document {
            self.listeners.emit(Change::Document);
        }
        self.save_view();
    }

    /// Save this window's view state, with the workspace's other windows,
    /// to this device's app data, in the background.
    pub(super) fn save_view(&mut self) {
        self.keep_view(true);
    }

    /// Hand this window's view state to the session, which saves it with
    /// the other windows' when `write` says so.
    pub(super) fn keep_view(&mut self, write: bool) {
        if self.workspace.is_none() || self.closed {
            return;
        }
        let (tabs, active) = self.stored_tabs(&self.tabs);
        let (side_tabs, side_active) = self.stored_tabs(&self.side_tabs);
        let expanded_folders = self
            .tree
            .as_ref()
            .map(FileTree::expanded_folders)
            .unwrap_or_default();
        let closed_tabs = self
            .tabs
            .closed()
            .iter()
            .map(|closed| StoredClosedTab {
                tab: closed.tab.clone(),
                index: closed.index,
            })
            .collect();
        let view = StoredWindow {
            tabs,
            active,
            expanded_folders,
            closed_tabs,
            side_panel: Some(StoredSidePanel {
                shown: self.layout.side_panel_shown || self.side_panel_waits,
                tabs: side_tabs,
                active: side_active,
            }),
        };
        self.session
            .save_window(self.key, self.opening, view, write);
    }

    /// `strip`'s tabs as the view state saves them, with where each PDF
    /// tab is in its PDF, and the active one's index.
    fn stored_tabs(&self, strip: &Tabs) -> (Vec<StoredTab>, Option<usize>) {
        let (mut tabs, active) = strip.stored();
        for stored in &mut tabs {
            let Some(path) = &stored.file else {
                continue;
            };
            stored.pdf = strip
                .list()
                .iter()
                .find(|tab| tab.file().is_some_and(|file| &file.relative_path == path))
                .and_then(|tab| self.viewers.pdfs.get(&tab.id()))
                .and_then(crate::pdf::PdfSession::place)
                .map(|place| StoredPdfPlace {
                    page: place.page,
                    down: place.down,
                    zoom: match place.zoom {
                        crate::PdfZoom::Scale(scale) => Some(scale),
                        crate::PdfZoom::FitWidth => None,
                    },
                });
        }
        (tabs, active)
    }

    /// Bring back a window's saved view state: the tabs whose file or
    /// page is still there, the active tab, the side panel and the open
    /// folders. Tabs for pages that haven't registered yet wait for them.
    pub(super) fn restore_view(&mut self, stored: StoredWindow) {
        self.side_panel_waits = false;
        if self.workspace.is_none() {
            self.tabs.restore(Vec::new(), None);
            self.side_tabs.restore(Vec::new(), None);
            self.sync_notes();
            self.sync_viewers();
            return;
        }
        if let Some(tree) = &mut self.tree {
            tree.expand_folders(stored.expanded_folders.iter().map(String::as_str));
        }
        let (restored, places) = self.restored_tabs(stored.tabs);
        self.tabs.restore(restored, stored.active);
        self.ensure_open_tab();
        let side_places = self.restore_side_panel(stored.side_panel);
        // Closed tabs find their files when you reopen them.
        self.tabs.set_closed(
            stored
                .closed_tabs
                .into_iter()
                .map(|closed| ClosedTab {
                    tab: closed.tab,
                    index: closed.index,
                    place: TabPlace::default(),
                })
                .collect(),
        );
        self.sync_notes();
        self.sync_viewers();
        for (tabs, places) in [(&self.tabs, &places), (&self.side_tabs, &side_places)] {
            for tab in tabs.list() {
                let place = tab.file().and_then(|file| places.get(&file.relative_path));
                if let (Some(place), Some(session)) = (place, self.viewers.pdfs.get_mut(&tab.id()))
                {
                    session.restore_place(crate::pdf::PdfPlace {
                        page: place.page,
                        down: place.down,
                        zoom: place
                            .zoom
                            .map_or(crate::PdfZoom::FitWidth, crate::PdfZoom::Scale),
                    });
                }
            }
        }
        // The session saves this window with the others from now on.
        self.keep_view(false);
    }

    /// Bring back the side panel's tabs, and show it if it was open. It
    /// stays hidden while it has no tab to show: until a plugin's page
    /// registers, or for good when its files are gone. Returns where its
    /// PDF tabs were.
    fn restore_side_panel(
        &mut self,
        stored: Option<StoredSidePanel>,
    ) -> HashMap<String, StoredPdfPlace> {
        let stored = stored.unwrap_or_default();
        let was_empty = stored.tabs.is_empty();
        let (restored, places) = self.restored_tabs(stored.tabs);
        let waiting = restored
            .iter()
            .any(|tab| matches!(tab, Restored::Waiting { .. }));
        self.side_tabs.restore(restored, stored.active);
        let has_tab = !self.side_tabs.list().is_empty();
        self.side_panel_waits = stored.shown && !has_tab && waiting;
        self.layout.side_panel_shown = stored.shown && (has_tab || was_empty);
        self.listeners.emit(Change::Layout);
        places
    }

    /// What each saved tab comes back as, and where each PDF tab was, by
    /// the path it opens at.
    fn restored_tabs(
        &self,
        stored: Vec<StoredTab>,
    ) -> (Vec<Restored>, HashMap<String, StoredPdfPlace>) {
        let mut places = HashMap::new();
        let restored = stored
            .into_iter()
            .map(|tab| match (tab.file, tab.page) {
                // A managed note moved while Noura was closed comes back at
                // its new path, and a file that opens in no tab stays
                // closed.
                (Some(path), None) => {
                    self.file_tab(&path, tab.object_id.as_deref())
                        .map_or(Restored::Gone, |file| {
                            if let (Some(place), TabContent::File { file, .. }) = (tab.pdf, &file) {
                                places.insert(file.relative_path.clone(), place);
                            }
                            Restored::Open(file, tab.preview)
                        })
                }
                // A browser pane open larger belongs to a run's browser,
                // which a relaunch doesn't keep.
                (None, Some(page_id)) if page_id.starts_with("browser-pane:") => Restored::Gone,
                (None, Some(page_id)) if !page_id.is_empty() => {
                    // Before 0.4.4 the Inbox had a page of its own, which
                    // the Files page's overview replaced.
                    let page_id = if page_id == "inbox" {
                        FILES_PAGE.to_owned()
                    } else {
                        page_id
                    };
                    match self.rail.page(&page_id) {
                        Some(page) => {
                            let content = TabContent::Page {
                                page_id: page.id.clone(),
                                title: page.title.clone(),
                            };
                            Restored::Open(content, tab.preview)
                        }
                        // A page that registers later, such as a plugin's,
                        // gets its tab back then.
                        None => Restored::Waiting {
                            page_id,
                            preview: tab.preview,
                        },
                    }
                }
                _ => Restored::Gone,
            })
            .collect();
        (restored, places)
    }
}

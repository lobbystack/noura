//! What people do to files from the tree: each action runs through the
//! files service, then updates the tree, the tabs and the notice.

use std::sync::{Mutex, PoisonError};

use local_core::WorkspaceEngine;

use super::{App, Change, Notice, NoticeKind};
use crate::{
    AppError, EntryKind, FileTree, OpenAs, Platform, TreeAction, TreeKey,
    files::{TreeEdit, file_name, remap, shown_name},
    operations::{join, renamed_path},
    session::Session,
    watch::Snapshot,
};

/// A tree row being renamed in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rename {
    pub relative_path: String,
    /// The name the field starts with: the row's shown name.
    pub name: String,
    /// Why Noura refused the last name typed.
    pub problem: Option<String>,
}

impl App {
    /// Create a note in `folder`, or in the current row's folder when
    /// `folder` is `None`, then select it and open it in a kept tab.
    pub fn new_note(&mut self, folder: Option<&str>) {
        // A new action replaces the last one's notice.
        self.dismiss_notice();
        let Some(workspace) = &self.workspace else {
            return;
        };
        let folder = folder.map_or_else(|| self.target_folder(), str::to_owned);
        match workspace.create_note(&folder, self.lang()) {
            Ok(path) => {
                self.show_own_change(&[TreeEdit::Added(&path, EntryKind::File)]);
                self.select(&path);
                self.open_file(&path, OpenAs::Kept);
            }
            Err(error) => self.show_notice("Couldn't create the note", error, None),
        }
    }

    /// Create a folder in `folder`, or in the current row's folder when
    /// `folder` is `None`, then select it and start renaming it.
    pub fn new_folder(&mut self, folder: Option<&str>) {
        // A new action replaces the last one's notice.
        self.dismiss_notice();
        let Some(workspace) = &self.workspace else {
            return;
        };
        let folder = folder.map_or_else(|| self.target_folder(), str::to_owned);
        match workspace.create_folder(&folder, self.lang()) {
            Ok(path) => {
                self.show_own_change(&[TreeEdit::Added(&path, EntryKind::Folder)]);
                self.select(&path);
                self.start_rename(&path);
            }
            Err(error) => self.show_notice("Couldn't create the folder", error, None),
        }
    }

    /// Move the item at `relative_path` into `folder` (`""` is the top of
    /// the workspace), then open that folder in the tree and select the
    /// item.
    pub fn move_into(&mut self, relative_path: &str, folder: &str) {
        // A new action replaces the last one's notice.
        self.dismiss_notice();
        if !self.save_before(relative_path, "moving it") {
            return;
        }
        let Some(workspace) = &self.workspace else {
            return;
        };
        match workspace.move_into(relative_path, folder) {
            Ok(to) if to == relative_path => {}
            Ok(to) => self.follow_move(relative_path, &to),
            Err(error) => {
                let title = format!("Couldn't move {}", self.quoted(relative_path));
                let to = join(folder, file_name(relative_path));
                self.follow_failed_change(relative_path, Some(&to));
                self.show_notice(&title, error, None);
            }
        }
    }

    /// Copy the file at `relative_path` next to itself, then select the
    /// copy and open it in a kept tab. A copy that opens in no tab, such as
    /// an archive, stays selected in the tree, and no other app opens it.
    pub fn duplicate(&mut self, relative_path: &str) {
        // A new action replaces the last one's notice.
        self.dismiss_notice();
        if !self.save_before(relative_path, "duplicating it") {
            return;
        }
        let Some(workspace) = &self.workspace else {
            return;
        };
        match workspace.duplicate(relative_path) {
            Ok(copy) => {
                self.show_own_change(&[TreeEdit::Added(&copy, EntryKind::File)]);
                self.select(&copy);
                if crate::viewers::opens_in_tab(&copy) {
                    self.open_file(&copy, OpenAs::Kept);
                }
            }
            Err(error) => {
                let title = format!("Couldn't duplicate {}", self.quoted(relative_path));
                // The copy may be on disk even so, when only syncing its
                // folder failed.
                if !self.follow_failed_change(relative_path, None) {
                    self.refresh_tree();
                }
                self.show_notice(&title, error, None);
            }
        }
    }

    /// The platform whose conventions the menus follow.
    pub fn platform(&self) -> Platform {
        self.system.platform()
    }

    /// Show the item at `relative_path` in the file manager.
    pub fn reveal(&mut self, relative_path: &str) {
        // A new action replaces the last one's notice.
        self.dismiss_notice();
        let Some(workspace) = &self.workspace else {
            return;
        };
        if let Err(error) = workspace.reveal(relative_path) {
            let title = format!("Couldn't show {}", self.quoted(relative_path));
            self.show_notice(&title, error, None);
        }
    }

    /// Show the workspace folder in the file manager.
    pub fn reveal_workspace(&mut self) {
        // A new action replaces the last one's notice.
        self.dismiss_notice();
        let Some(workspace) = &self.workspace else {
            return;
        };
        if let Err(error) = workspace.reveal_root() {
            self.settings_notice(
                "Couldn't show the workspace",
                &error.message,
                NoticeKind::Problem,
            );
        }
    }

    /// Put the workspace path of the item at `relative_path` on the
    /// clipboard.
    pub fn copy_path(&mut self, relative_path: &str) {
        // A new action replaces the last one's notice.
        self.dismiss_notice();
        let Some(workspace) = &self.workspace else {
            return;
        };
        if let Err(error) = workspace.copy_path(relative_path) {
            let title = format!("Couldn't copy the path of {}", self.quoted(relative_path));
            self.show_notice(&title, error, None);
        }
    }

    /// Whether the menus offer Open in Terminal.
    pub fn can_open_terminal(&self) -> bool {
        self.platform().has_terminal()
    }

    /// Open a terminal in the folder at `relative_path`, or in the folder
    /// that holds the file there.
    pub fn open_terminal(&mut self, relative_path: &str) {
        // A new action replaces the last one's notice.
        self.dismiss_notice();
        let Some(workspace) = &self.workspace else {
            return;
        };
        if let Err(error) = workspace.open_terminal(relative_path) {
            self.show_notice("Couldn't open a terminal", error, None);
        }
    }

    /// Handle a key pressed while the tree has focus. Opening, renaming
    /// and trashing happen here; the tree's owner gets the actions it has
    /// to draw, such as a row's menu.
    pub fn press_tree_key(&mut self, key: TreeKey) -> Option<TreeAction> {
        let tree = self.tree.as_ref()?;
        if key == TreeKey::Enter {
            let current = tree.focused().map(|row| &tree.rows()[row]);
            let open = self.document().map(|file| &file.relative_path);
            if let Some(row) = current
                && row.kind == EntryKind::File
                && Some(&row.relative_path) == open
            {
                let path = row.relative_path.clone();
                self.start_rename(&path);
                return None;
            }
        }
        let action = self.change_tree(|tree| tree.press(key))?;
        self.apply(action)
    }

    /// Carry out what the tree asked for. Returns the actions the tree's
    /// owner has to carry out itself.
    pub fn apply(&mut self, action: TreeAction) -> Option<TreeAction> {
        match action {
            TreeAction::OpenFile { relative_path } => {
                self.open_file(&relative_path, OpenAs::Preview);
            }
            TreeAction::Rename { relative_path } => self.start_rename(&relative_path),
            TreeAction::Trash { relative_path } => self.request_trash(&relative_path),
            TreeAction::Move {
                relative_path,
                folder,
            } => self.move_into(&relative_path, &folder),
            menu @ TreeAction::Menu { .. } => return Some(menu),
        }
        None
    }

    /// Close every folder in the tree.
    pub fn collapse_all(&mut self) {
        if self
            .change_tree(|tree| {
                tree.collapse_all();
                Some(())
            })
            .is_some()
        {
            self.listeners.emit(Change::Tree);
        }
    }

    /// Move to the trash, as Move to Trash does: a file goes at once, and
    /// a folder waits for [`App::confirm_trash`] after
    /// [`App::pending_trash`] asks.
    pub fn request_trash(&mut self, relative_path: &str) {
        match self.trash_question(relative_path) {
            Some(question) => {
                self.pending_trash = Some((relative_path.to_owned(), question));
                self.listeners.emit(Change::Tree);
            }
            None => self.trash(relative_path),
        }
    }

    /// The folder waiting to go to the trash, and what to ask first.
    pub fn pending_trash(&self) -> Option<(&str, &str)> {
        self.pending_trash
            .as_ref()
            .map(|(path, question)| (path.as_str(), question.as_str()))
    }

    /// Move the folder waiting in [`App::pending_trash`] to the trash.
    pub fn confirm_trash(&mut self) {
        if let Some((path, _)) = self.pending_trash.take() {
            self.trash(&path);
        }
    }

    /// Keep the folder waiting in [`App::pending_trash`].
    pub fn cancel_trash(&mut self) {
        if self.pending_trash.take().is_some() {
            self.listeners.emit(Change::Tree);
        }
    }

    /// What to ask before moving the item at `relative_path` to the trash:
    /// a folder asks first, and a file goes without asking.
    pub fn trash_question(&self, relative_path: &str) -> Option<String> {
        if !self.tree.as_ref()?.is_folder(relative_path) {
            return None;
        }
        let question = format!("Move {} to the trash?", self.quoted(relative_path));
        Some(self.lang().message(&question).into_owned())
    }

    /// Move the item at `relative_path` to the trash and say which trash it
    /// went to. The tabs of the item and of everything inside it close,
    /// and the next row becomes current.
    pub fn trash(&mut self, relative_path: &str) {
        self.trash_item(relative_path, true);
    }

    /// Move the item at `relative_path` to the trash, as [`Self::trash`]
    /// does. With `next_row`, the row after it becomes current in the
    /// tree. The notice offers to undo it for a file.
    pub(super) fn trash_item(&mut self, relative_path: &str, next_row: bool) {
        // A new action replaces the last one's notice.
        self.dismiss_notice();
        if !self.save_before(relative_path, "moving it to the trash") {
            return;
        }
        let Some(workspace) = &self.workspace else {
            return;
        };
        let quoted = self.quoted(relative_path);
        let next = next_row
            .then(|| self.row_after_removing(relative_path))
            .flatten();
        let kept = workspace.engine().keep_file(relative_path);
        match workspace.trash(relative_path) {
            Ok(place) => {
                self.writes.forget(relative_path);
                self.close_inside(relative_path);
                let removed = [TreeEdit::Removed(relative_path)];
                if kept.is_some() {
                    self.show_change(&removed);
                } else {
                    self.show_own_change(&removed);
                }
                if let Some(next) = next {
                    self.select(&next);
                }
                match place {
                    None => self.show_done(
                        &format!("Moved {quoted} to the trash"),
                        String::new(),
                        false,
                    ),
                    Some(_) => self.show_done(
                        &format!("Moved {quoted} to .noura/trash"),
                        String::new(),
                        true,
                    ),
                }
                if let Some(file) = kept {
                    self.offer_restore(file, next_row);
                }
            }
            Err(error) => {
                self.follow_failed_change(relative_path, None);
                self.show_notice(&format!("Couldn't move {quoted} to the trash"), error, None);
            }
        }
    }

    /// The row that becomes current once the item at `relative_path`
    /// leaves: the next row outside it, or else the row before it.
    fn row_after_removing(&self, relative_path: &str) -> Option<String> {
        let rows = self.tree.as_ref()?.rows();
        let index = rows
            .iter()
            .position(|row| row.relative_path == relative_path)?;
        rows[index + 1..]
            .iter()
            .find(|row| remap(&row.relative_path, relative_path, relative_path).is_none())
            .or_else(|| index.checked_sub(1).map(|before| &rows[before]))
            .map(|row| row.relative_path.clone())
    }

    /// The row being renamed in place.
    pub fn renaming(&self) -> Option<&Rename> {
        self.renaming.as_ref()
    }

    /// Start renaming the item at `relative_path` in place.
    pub fn start_rename(&mut self, relative_path: &str) {
        if !self.select(relative_path) {
            return;
        }
        let Some(tree) = &self.tree else {
            return;
        };
        let name = tree
            .focused()
            .map(|row| tree.rows()[row].name.clone())
            .unwrap_or_default();
        self.renaming = Some(Rename {
            relative_path: relative_path.to_owned(),
            name,
            problem: None,
        });
        self.listeners.emit(Change::Tree);
    }

    /// Rename the row being renamed to `name`. Returns whether renaming
    /// stopped. When Noura refuses the name, renaming goes on and
    /// [`Rename::problem`] says why. When the item left its place anyway,
    /// renaming stops, the tree shows where the item is, and a notice says
    /// what went wrong.
    pub fn commit_rename(&mut self, name: &str) -> bool {
        let (Some(_), Some(rename)) = (&self.workspace, &mut self.renaming) else {
            return false;
        };
        if name == rename.name {
            self.cancel_rename();
            return true;
        }
        let from = rename.relative_path.clone();
        if !self.save_before(&from, "renaming it") {
            self.renaming = None;
            self.listeners.emit(Change::Tree);
            return true;
        }
        let Some(workspace) = &self.workspace else {
            return false;
        };
        match workspace.rename(&from, name) {
            Ok(to) => {
                self.renaming = None;
                self.dismiss_notice();
                self.follow_move(&from, &to);
                true
            }
            Err(error) => {
                let is_folder = self.tree.as_ref().is_some_and(|tree| tree.is_folder(&from));
                let title = format!("Couldn't rename {}", self.quoted(&from));
                let to = renamed_path(&from, name, is_folder);
                if self.follow_failed_change(&from, Some(&to)) {
                    self.renaming = None;
                    self.show_notice(&title, error, None);
                    self.listeners.emit(Change::Tree);
                    return true;
                }
                if let Some(rename) = &mut self.renaming {
                    rename.problem = Some(error.message);
                }
                self.listeners.emit(Change::Tree);
                false
            }
        }
    }

    /// Rename the row being renamed to `name` and stop renaming, as when
    /// you leave the field. When Noura refuses the name, the row keeps its
    /// old name and a notice says why.
    pub fn finish_rename(&mut self, name: &str) {
        let Some(path) = self
            .renaming
            .as_ref()
            .map(|rename| rename.relative_path.clone())
        else {
            return;
        };
        if self.commit_rename(name) {
            return;
        }
        let problem = self
            .renaming
            .take()
            .and_then(|rename| rename.problem)
            .unwrap_or_default();
        let title = format!("Couldn't rename {}", self.quoted(&path));
        self.show_notice(&title, AppError::new("rename_failed", problem), None);
        self.listeners.emit(Change::Tree);
    }

    /// Stop renaming and keep the old name.
    pub fn cancel_rename(&mut self) {
        if self.renaming.take().is_some() {
            self.listeners.emit(Change::Tree);
        }
    }

    /// The item's shown name in curly quotes, for notices.
    pub(super) fn quoted(&self, relative_path: &str) -> String {
        let is_folder = self
            .tree
            .as_ref()
            .is_some_and(|tree| tree.is_folder(relative_path));
        let kind = if is_folder {
            EntryKind::Folder
        } else {
            EntryKind::File
        };
        format!(
            "\u{201c}{}\u{201d}",
            shown_name(file_name(relative_path), kind)
        )
    }

    /// Every folder in the open workspace, in natural tree order.
    pub fn workspace_folders(&self) -> Vec<String> {
        self.tree
            .as_ref()
            .map(crate::FileTree::folders)
            .unwrap_or_default()
    }

    /// Where new notes go when no folder is chosen explicitly.
    pub fn new_note_location(&self) -> &crate::NewNoteLocation {
        &self.new_note_location
    }

    /// Set where new notes go when no folder is chosen explicitly.
    pub fn set_new_note_location(&mut self, location: crate::NewNoteLocation) {
        if self.new_note_location != location {
            self.new_note_location = location;
            self.sync_workspace_ui();
        }
    }

    fn target_folder(&self) -> String {
        match &self.new_note_location {
            crate::NewNoteLocation::CurrentFolder => self
                .tree
                .as_ref()
                .map(|tree| tree.target_folder())
                .unwrap_or_default(),
            crate::NewNoteLocation::WorkspaceRoot => String::new(),
            crate::NewNoteLocation::Folder(path) => {
                if self.tree.as_ref().is_some_and(|tree| tree.has_folder(path)) {
                    path.clone()
                } else {
                    String::new()
                }
            }
        }
    }

    /// Open the folders above the item at `relative_path` and make its row
    /// current. Returns whether the tree shows the item.
    pub(super) fn select(&mut self, relative_path: &str) -> bool {
        self.change_tree(|tree| Some(tree.select(relative_path)))
            .unwrap_or(false)
    }

    /// After a change that failed, the item at `from` may have left its
    /// place anyway: another app moved it, or Noura moved it and only
    /// syncing its folder failed. Then the tree reads the files again, and
    /// the item's tabs follow it to `to` when it's there and close
    /// otherwise. Returns whether the item left.
    pub(super) fn follow_failed_change(&mut self, from: &str, to: Option<&str>) -> bool {
        let Some(workspace) = &self.workspace else {
            return false;
        };
        if !workspace.has_left(from) {
            return false;
        }
        let arrived = to.filter(|to| workspace.contains(to));
        match arrived {
            Some(to) => self.follow_move(from, to),
            None => {
                // Another app moved it, so the tree reads the files now to
                // show where.
                self.writes.forget(from);
                self.close_inside(from);
                self.refresh_tree();
            }
        }
        true
    }

    /// Close the tabs of the item at `relative_path` and of everything
    /// inside it, and stop renaming when the row being renamed is one of
    /// them.
    pub(super) fn close_inside(&mut self, relative_path: &str) {
        self.close_tabs_inside(relative_path);
        if self.renaming.as_ref().is_some_and(|rename| {
            remap(&rename.relative_path, relative_path, relative_path).is_some()
        }) {
            self.renaming = None;
        }
    }

    /// After the item at `from` moved to `to`: its tabs and open folders
    /// follow it, and the tree reads the files again and selects it.
    pub(super) fn follow_move(&mut self, from: &str, to: &str) {
        self.writes.moved(from, to);
        self.move_tabs(from, to);
        self.show_own_change(&[TreeEdit::Moved(from, to)]);
        self.select(to);
        if let Some(rename) = &mut self.renaming
            && let Some(path) = remap(&rename.relative_path, from, to)
        {
            rename.relative_path = path;
        }
    }

    /// Read the tree again now, keeping open folders and the current row,
    /// as after a change whose effect on the tree Noura can't tell.
    pub(super) fn refresh_tree(&mut self) {
        let Some(workspace) = &self.workspace else {
            return;
        };
        // The session keeps a newer listing the watch thread made, and the
        // watch thread compares its next listings with this one.
        let listing = Snapshot::of(workspace.engine(), workspace.root());
        self.replace_tree(listing);
    }

    /// Show `edits`, changes Noura just made to the files, in this
    /// window's tree at once, keeping open folders and the current row,
    /// which follow an item that moved. The files are listed again on
    /// another thread, and every window shows that listing, with its
    /// problems, once it's done. Listing a large workspace takes a while,
    /// so the window doesn't wait for it. What you did before can't be
    /// undone anymore.
    pub(super) fn show_own_change(&mut self, edits: &[TreeEdit<'_>]) {
        if !edits.is_empty() {
            self.end_undo();
        }
        self.show_change(edits);
    }

    /// Do what [`Self::show_own_change`] does for a change you can undo or
    /// just undid, or that you didn't make yourself.
    pub(super) fn show_change(&mut self, edits: &[TreeEdit<'_>]) {
        let Some(workspace) = &self.workspace else {
            return;
        };
        let counts = workspace.engine().change_counts();
        let mut moves = Vec::new();
        for edit in edits {
            if let TreeEdit::Moved(from, to) = *edit {
                self.session.record_move(self.opening, from, to, counts);
                moves.push((from, to));
            }
        }
        self.own_counts = Some(counts);
        if let Some(tree) = &self.tree {
            let tree = tree.edited(edits);
            self.show_tree(tree, &moves);
        }
        if let Some(page) = self.active_tab().and_then(|tab| tab.page_id()) {
            let _ = self.session.plugins().frame().page(page);
        }
        self.relist();
    }

    /// List the files on another thread and publish the listing to every
    /// window. A listing that starts while one runs waits for it, then
    /// runs once.
    pub(super) fn relist(&mut self) {
        let Some(workspace) = &self.workspace else {
            return;
        };
        let Some(previous) = self.relisting.start() else {
            return;
        };
        if let Some(previous) = previous
            && previous.thread().id() != std::thread::current().id()
        {
            let _ = previous.join();
        }
        let relisting = self.relisting.clone();
        let session = self.session.clone();
        let engine = workspace.shared_engine();
        let root = workspace.root().to_owned();
        let opening = self.opening;
        let spawned = std::thread::Builder::new()
            .name("workspace-relist".into())
            .spawn(move || {
                // Local variables drop in reverse declaration order, so
                // `engine` (and its SQLite handles) always drops before
                // `session` even on unwind.
                let session = session;
                let engine = engine;
                relisting.run(&session, &engine, &root, opening);
            });
        match spawned {
            Ok(thread) => self.relisting.attach(thread),
            Err(error) => {
                tracing::warn!(%error, "could not start listing the files");
                self.relisting.stop();
                self.refresh_tree();
            }
        }
    }

    /// Whether this window waits for a listing of the files: one running
    /// on another thread, or one the session holds that the window hasn't
    /// shown yet. A file on its way back from the trash comes with one.
    pub fn is_listing(&self) -> bool {
        !self.restoring.is_empty()
            || self.relisting.is_running()
            || self.session.listing_version() > self.listing_seen
    }

    /// Say why the last listing on another thread failed.
    pub(super) fn poll_relisting(&mut self) -> bool {
        let Some(error) = self.relisting.take_failure() else {
            return false;
        };
        self.own_counts = None;
        self.show_notice("Couldn't read the files", error, None);
        true
    }

    /// Say where an action's result went. The notice goes by itself unless
    /// it `stays`.
    pub(super) fn show_done(&mut self, title: &str, message: String, stays: bool) {
        self.put_notice(Notice {
            title: title.to_owned(),
            message,
            remove_recent: None,
            create_note: None,
            settings_page: None,
            kind: NoticeKind::Done,
            stays,
        });
    }
}

/// The listing of the files a window runs on another thread after its own
/// changes.
#[derive(Default)]
pub(crate) struct Relisting(Mutex<RelistState>);

#[derive(Default)]
struct RelistState {
    running: bool,
    /// Another listing was asked for while one ran.
    again: bool,
    /// Why the last listing failed, until the window says so.
    failed: Option<AppError>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// One-shot test hook run at the start of the worker thread.
    #[cfg(test)]
    before_run: Option<Box<dyn FnOnce() + Send>>,
}

impl Relisting {
    fn lock(&self) -> std::sync::MutexGuard<'_, RelistState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ask for a listing. Returns `Some(previous)` when a thread must start
    /// for it (with any finished previous handle to reap first), or `None`
    /// when the running thread will list again once it ends.
    fn start(&self) -> Option<Option<std::thread::JoinHandle<()>>> {
        let mut state = self.lock();
        if state.running {
            state.again = true;
            return None;
        }
        state.running = true;
        Some(state.thread.take())
    }

    fn attach(&self, thread: std::thread::JoinHandle<()>) {
        self.lock().thread = Some(thread);
    }

    fn stop(&self) {
        let mut state = self.lock();
        state.running = false;
        state.again = false;
    }

    /// Wait for any running listing thread to finish, so its workspace
    /// engine handle drops before this returns. With `cancel_pending`, a
    /// queued follow-up pass is skipped.
    pub(crate) fn finish(&self, cancel_pending: bool) {
        let thread = {
            let mut state = self.lock();
            if cancel_pending {
                state.again = false;
            }
            state.thread.take()
        };
        if let Some(thread) = thread
            && thread.thread().id() != std::thread::current().id()
        {
            let _ = thread.join();
        }
    }

    #[cfg(test)]
    pub(crate) fn set_before_run(&self, hook: impl FnOnce() + Send + 'static) {
        self.lock().before_run = Some(Box::new(hook));
    }

    fn is_running(&self) -> bool {
        self.lock().running
    }

    fn take_failure(&self) -> Option<AppError> {
        self.lock().failed.take()
    }

    /// List the files until no listing waits, publishing each to every
    /// window of the workspace opening `opening`.
    fn run(&self, session: &Session, engine: &WorkspaceEngine, root: &str, opening: u64) {
        #[cfg(test)]
        if let Some(hook) = self.lock().before_run.take() {
            hook();
        }
        loop {
            match Snapshot::of(engine, root) {
                Ok((snapshot, counts)) => {
                    let tree = FileTree::from_entries(&snapshot.entries);
                    let problems = session.problems_with_schemas(engine, &snapshot.problems);
                    session.publish_listing(None, opening, &tree, &snapshot, &problems, counts);
                }
                Err(error) => {
                    tracing::warn!(code = %error.code, "could not list the workspace");
                    self.lock().failed = Some(error);
                    session.wake_windows();
                }
            }
            let mut state = self.lock();
            if !state.again {
                state.running = false;
                return;
            }
            state.again = false;
        }
    }
}

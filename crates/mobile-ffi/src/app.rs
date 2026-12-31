//! The UniFFI object SwiftUI drives.
//!
//! Every command takes the app lock, adapts the request to `app-core`'s
//! typed API, and projects the result back into owned FFI records. Waiting
//! commands call `App::poll` until the kernel settles or a deadline passes.

use std::{
    collections::{HashMap, HashSet},
    path::{Component, Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use app_core::account::live::{LiveAccount, OpenBrowser};
use app_core::{
    App, AppError, Appearance as CoreAppearance, LanguageChoice as CoreLanguageChoice,
    LineWidth as CoreLineWidth, NoteChanges, OpenAs, SearchQuery, TextSize as CoreTextSize,
    Workspace, account::Id as CoreId, i18n::Lang,
};
use serde_json::Value;

use crate::{
    notifier::{self, ListenerRegistry},
    snapshot::{self, TabMap},
    system::{MobileNotifier, MobileSystem},
    types::*,
};

/// The URL scheme the iOS app registers for its browser sign-in session.
const AUTH_CALLBACK_SCHEME: &str = "noura";

const OPEN_TIMEOUT: Duration = Duration::from_secs(30);
const SAVE_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_SEARCH_LIMIT: u32 = app_core::SEARCH_LIMIT;

struct Inner {
    app: App,
    tabs: TabMap,
    versions: HashMap<app_core::TabId, usize>,
}

impl Inner {
    fn next_version(&mut self, tab: app_core::TabId) -> usize {
        let version = self.versions.entry(tab).or_insert(0);
        *version += 1;
        *version
    }

    fn workspace(&self) -> Result<&Workspace, MobileError> {
        let lang = self.app.lang();
        self.app.workspace().ok_or_else(|| MobileError::NotReady {
            message: lang
                .pick(
                    "Open a workspace first.",
                    "Ouvrez d’abord un espace de travail.",
                    "Abre primero un espacio de trabajo.",
                )
                .to_owned(),
        })
    }
}

/// What became of asking sync to save what you typed in a synced note.
#[derive(uniffi::Object)]
pub struct MobileTypingSave {
    save: app_core::account::live::TypingSave,
}

#[uniffi::export]
impl MobileTypingSave {
    /// Whether every word typed before the call is on disk, or `None` while
    /// the sync thread is at it.
    pub fn on_disk(&self) -> Option<bool> {
        self.save.on_disk()
    }
}

/// The mobile kernel facade: one app window and its wakeup stream.
#[derive(uniffi::Object)]
pub struct MobileApp {
    inner: Mutex<Inner>,
    config: MobileConfig,
    platform: Arc<dyn PlatformBridge>,
    device_name: Arc<std::sync::RwLock<Option<String>>>,
    notifier: Arc<MobileNotifier>,
    account: Arc<LiveAccount>,
    listeners: Arc<ListenerRegistry>,
    next_listener: AtomicU64,
}

/// A text-mode note's document on the collaboration sandbox, as the native
/// editor sees it: the editor sends UTF-16 splices to the document and polls
/// the splices collaborators, undo and redo made.
#[derive(uniffi::Object)]
pub struct MobileTextDocument {
    rid: String,
    document: Mutex<Box<dyn editor_core::text_mode::CollabDocument>>,
}

/// `text` with `splice`, counted in UTF-16 units, applied.
fn spliced(text: &str, splice: &TextSpliceSnapshot) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let at = |place: u32| {
        usize::try_from(place)
            .unwrap_or(usize::MAX)
            .min(units.len())
    };
    let start = at(splice.start);
    let end = at(splice.start.saturating_add(splice.removed));
    let mut next = String::from_utf16_lossy(&units[..start]);
    next.push_str(&splice.inserted);
    next.push_str(&String::from_utf16_lossy(&units[end..]));
    next
}

#[uniffi::export]
impl MobileTextDocument {
    /// The stable object ID of the note whose document this is.
    pub fn rid(&self) -> String {
        self.rid.clone()
    }

    /// Apply one splice of this editor's text to the document.
    pub fn edit(&self, start: u32, removed: u32, inserted: String) {
        self.edit_splices(
            vec![TextSpliceSnapshot {
                start,
                removed,
                inserted,
            }],
            true,
        );
    }

    /// Apply several splices made on this device, each against the text the
    /// one before it left. `undoable` is false for an outside edit.
    pub fn edit_splices(&self, splices: Vec<TextSpliceSnapshot>, undoable: bool) {
        let splices = splices
            .into_iter()
            .map(|splice| editor_core::text_mode::Utf16Splice {
                start: usize::try_from(splice.start).unwrap_or(usize::MAX),
                removed: usize::try_from(splice.removed).unwrap_or(usize::MAX),
                inserted: splice.inserted,
            })
            .collect();
        self.document
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .edit(splices, undoable);
    }

    /// Ask the document to take back your last undo step.
    pub fn undo(&self) {
        self.document
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .undo();
    }

    /// Ask the document to reapply your last undone step.
    pub fn redo(&self) {
        self.document
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .redo();
    }

    pub fn can_undo(&self) -> bool {
        self.document
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.document
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .can_redo()
    }

    /// Take the changes the document made since the last call, each against
    /// the editor's text once the ones before it apply.
    pub fn poll(&self) -> Vec<TextSpliceSnapshot> {
        self.document
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .poll()
            .into_iter()
            .map(|splice| TextSpliceSnapshot {
                start: u32::try_from(splice.start).unwrap_or(u32::MAX),
                removed: u32::try_from(splice.removed).unwrap_or(u32::MAX),
                inserted: splice.inserted,
            })
            .collect()
    }
}

#[uniffi::export]
impl MobileApp {
    /// Launch the kernel with explicit container paths and the native
    /// platform bridge. The last workspace, when there is one, starts
    /// reopening in the background; [`MobileApp::wait_for_ready`] waits
    /// for that first screen.
    #[uniffi::constructor]
    pub fn launch(
        config: MobileConfig,
        platform: Arc<dyn PlatformBridge>,
    ) -> Result<Arc<Self>, MobileError> {
        if config.app_data_path.trim().is_empty() {
            return Err(MobileError::InvalidInput {
                message: "app_data_path is empty.".to_owned(),
            });
        }
        let app_data = PathBuf::from(&config.app_data_path);
        std::fs::create_dir_all(&app_data).map_err(|error| MobileError::Core {
            code: "app_data_unavailable".to_owned(),
            message: format!("Noura couldn't create its app data folder: {}", error),
        })?;
        // Ready before the first note opens.
        std::thread::spawn(crate::fonts::database);
        if config.tablet {
            app_core::copy::name_tablet();
        }
        let device_name = Arc::new(std::sync::RwLock::new(config.device_name.clone()));
        let notifications = Arc::new(MobileNotifier::new());
        let system = Arc::new(MobileSystem::new(
            config.clone(),
            platform.clone(),
            device_name.clone(),
            notifications.clone(),
        ));
        let app = App::launch_with(&app_data, system);
        let mut app = app;
        app.set_executor_role(app_core::ExecutorRole::ClientOnly);
        let secrets = app.device_secrets();
        let browser = platform.clone();
        let open_browser: OpenBrowser = Arc::new(move |url: &str| {
            browser.open_auth_url(url.to_owned(), AUTH_CALLBACK_SCHEME.to_owned());
            Ok(())
        });
        let name_reader = device_name.clone();
        let account = Arc::new(LiveAccount::start_with_device_name(
            app_data.clone(),
            secrets,
            open_browser,
            Arc::new(move || {
                name_reader
                    .read()
                    .unwrap_or_else(|error| error.into_inner())
                    .clone()
            }),
        ));
        app.set_account_backend(account.clone());
        app.set_folder_sync_backend(account.clone());
        app.set_share_backend(account.clone());
        app.set_members_backend(account.clone());
        let listeners = Arc::new(ListenerRegistry::default());
        notifier::start(&app, listeners.clone());
        Ok(Arc::new(Self {
            inner: Mutex::new(Inner {
                app,
                tabs: TabMap::default(),
                versions: HashMap::new(),
            }),
            config,
            platform,
            device_name,
            notifier: notifications,
            account,
            listeners,
            next_listener: AtomicU64::new(1),
        }))
    }

    /// Attach the native local-notification bridge so plugin reminders can
    /// schedule through `UNUserNotificationCenter`.
    pub fn set_notification_bridge(&self, bridge: Arc<dyn NotificationBridge>) {
        self.notifier.set_bridge(bridge);
    }

    /// Forward a notification tap or action button (`Done`, `Snooze`) from
    /// Swift into the kernel reminder scheduler.
    pub fn notification_acted(&self, key: String, action: Option<String>) {
        self.notifier.acted(key, action);
    }

    /// Update this device's operating-system name (for example, after
    /// returning to the foreground) and wake sync when it changes.
    pub fn update_device_name(&self, name: Option<String>) {
        let changed = {
            let mut slot = self
                .device_name
                .write()
                .unwrap_or_else(|error| error.into_inner());
            if *slot == name {
                false
            } else {
                *slot = name;
                true
            }
        };
        if changed {
            self.account.wake();
        }
    }

    /// Register a listener for coalesced change wakeups. Returns the
    /// listener's handle for [`MobileApp::unsubscribe`].
    pub fn subscribe(&self, listener: Arc<dyn AppListener>) -> u64 {
        let id = self.next_listener.fetch_add(1, Ordering::Relaxed);
        self.listeners.insert(id, listener);
        id
    }

    /// Remove a wakeup listener.
    pub fn unsubscribe(&self, id: u64) {
        self.listeners.remove(id);
    }

    /// Apply finished background work now. Called by snapshots too; Swift
    /// may call it from a timer when it wants plugin or AI progress even
    /// without a wakeup.
    pub fn poll(&self) -> bool {
        let mut inner = self.lock();
        inner.app.poll()
    }

    /// A full snapshot of the window after applying pending background
    /// work.
    pub fn snapshot(&self) -> AppSnapshot {
        let mut inner = self.lock();
        inner.app.poll();
        {
            let Inner { app, tabs, .. } = &mut *inner;
            snapshot::app_snapshot(app, &self.config, tabs)
        }
    }

    /// The first screen's state: recents, the current workspace, platform
    /// info and preferences.
    pub fn initial_state(&self) -> InitialState {
        let mut inner = self.lock();
        inner.app.poll();
        snapshot::initial_state(&inner.app, &self.config)
    }

    /// Wait for the launch reopening to settle, up to `timeout_ms`
    /// (30 seconds by default), and return the initial state.
    pub fn wait_for_ready(&self, timeout_ms: Option<u32>) -> Result<InitialState, MobileError> {
        let mut inner = self.lock();
        let deadline = deadline(timeout_ms, OPEN_TIMEOUT);
        loop {
            inner.app.poll();
            if !matches!(inner.app.screen(), app_core::Screen::Loading) {
                break;
            }
            if Instant::now() >= deadline {
                return Err(opening_timeout(&inner));
            }
            thread::sleep(Duration::from_millis(5));
        }
        Ok(snapshot::initial_state(&inner.app, &self.config))
    }

    /// Open the workspace in `folder_path`, or make a new one in a plain
    /// folder, and wait until it is ready.
    pub fn open_workspace(&self, folder_path: String) -> Result<AppSnapshot, MobileError> {
        let target = parse_folder(&folder_path)?;
        let mut inner = self.lock();
        settle(&mut inner)?;
        if inner.app.workspace().is_some_and(|workspace| {
            same_folder(Path::new(workspace.root()), &target) && workspace.is_there()
        }) {
            return Ok(self.snapshot_locked(&mut inner));
        }
        inner.app.dismiss_notice();
        inner.app.open_folder(target.clone());
        self.wait_for_workspace(&mut inner, Some(&target), None)?;
        Ok(self.snapshot_locked(&mut inner))
    }

    /// Whether the open workspace's folder still holds it. Without one open,
    /// there is nothing to miss.
    pub fn is_workspace_there(&self) -> bool {
        self.lock()
            .app
            .workspace()
            .is_none_or(app_core::Workspace::is_there)
    }

    /// Open the folder the person chose: the workspace it holds, or a new one
    /// around the files in it. Refuses one inside another workspace or around
    /// one.
    pub fn open_chosen_folder(&self, folder_path: String) -> Result<AppSnapshot, MobileError> {
        let target = parse_folder(&folder_path)?;
        let known: Vec<PathBuf> = self
            .lock()
            .app
            .recents()
            .iter()
            .map(|recent| PathBuf::from(&recent.path))
            .collect();
        if crate::startup::overlaps_a_workspace(&target, &known) {
            return Err(MobileError::Core {
                code: "workspace_overlaps".to_owned(),
                message: "A workspace can't hold another one.".to_owned(),
            });
        }
        app_core::relocate_to(Path::new(&self.config.app_data_path), &target);
        self.open_workspace(folder_path)
    }

    /// Create a workspace in `folder_path` if needed and open it. A folder
    /// that already holds a workspace is refused; use `open_workspace`.
    pub fn create_workspace(&self, folder_path: String) -> Result<AppSnapshot, MobileError> {
        let target = parse_folder(&folder_path)?;
        let mut inner = self.lock();
        settle(&mut inner)?;
        inner.app.dismiss_notice();
        inner.app.create_workspace(target.clone());
        self.wait_for_workspace(&mut inner, Some(&target), None)?;
        Ok(self.snapshot_locked(&mut inner))
    }

    /// Open a workspace from the recent list.
    pub fn open_recent(&self, workspace_id: String) -> Result<AppSnapshot, MobileError> {
        let mut inner = self.lock();
        settle(&mut inner)?;
        if inner
            .app
            .workspace()
            .is_some_and(|workspace| workspace.id() == workspace_id)
        {
            return Ok(self.snapshot_locked(&mut inner));
        }
        let name = inner
            .app
            .recents()
            .iter()
            .find(|recent| recent.workspace_id == workspace_id)
            .map_or_else(String::new, |recent| recent.name.clone());
        inner.app.dismiss_notice();
        inner.app.open_recent(&workspace_id);
        let before = inner.app.notice().cloned();
        let deadline = Instant::now() + OPEN_TIMEOUT;
        let mut failure = None;
        loop {
            inner.app.poll();
            if inner
                .app
                .workspace()
                .is_some_and(|workspace| workspace.id() == workspace_id)
            {
                break;
            }
            if let Some(notice) = inner.app.notice()
                && notice.kind == app_core::NoticeKind::Problem
                && Some(notice) != before.as_ref()
            {
                failure = Some(notice.message.clone());
                break;
            }
            if Instant::now() >= deadline {
                return Err(MobileError::Timeout {
                    message: format!("Couldn't open \u{201c}{name}\u{201d} in time."),
                });
            }
            thread::sleep(Duration::from_millis(5));
        }
        if let Some(message) = failure {
            return Err(MobileError::Core {
                code: "open_failed".to_owned(),
                message,
            });
        }
        Ok(self.snapshot_locked(&mut inner))
    }

    /// Retry the workspace the launch couldn't reopen.
    pub fn try_again(&self) -> Result<AppSnapshot, MobileError> {
        let mut inner = self.lock();
        inner.app.try_again();
        let deadline = Instant::now() + OPEN_TIMEOUT;
        loop {
            inner.app.poll();
            if !matches!(inner.app.screen(), app_core::Screen::Loading) && !inner.app.is_busy() {
                break;
            }
            if Instant::now() >= deadline {
                return Err(opening_timeout(&inner));
            }
            thread::sleep(Duration::from_millis(5));
        }
        Ok(self.snapshot_locked(&mut inner))
    }

    /// Drop a workspace from the recent list. Its folder stays as it is.
    pub fn remove_recent(&self, workspace_id: String) -> AppSnapshot {
        let mut inner = self.lock();
        inner.app.remove_recent(&workspace_id);
        self.snapshot_locked(&mut inner)
    }

    /// Dismiss the current notice.
    pub fn dismiss_notice(&self) {
        let mut inner = self.lock();
        inner.app.dismiss_notice();
    }

    /// Keep the text the notice offers until [`Self::forget_unsaved`], in
    /// case the app ends before you answer.
    pub fn keep_notice_text(&self) {
        self.lock().app.keep_notice_text();
    }

    /// You copied or dismissed `text`, which wasn't saved. It isn't offered
    /// again.
    pub fn forget_unsaved(&self, text: String) {
        self.lock().app.forget_unsaved(&text);
    }

    /// The visible file tree, open folders and inline rename.
    pub fn file_tree(&self) -> FileTreeSnapshot {
        let mut inner = self.lock();
        inner.app.poll();
        snapshot::file_tree(&inner.app)
    }

    /// The file tree with every folder open, for a client that browses one
    /// folder at a time and needs them all.
    pub fn whole_file_tree(&self) -> FileTreeSnapshot {
        let mut inner = self.lock();
        inner.app.poll();
        // An opened folder's rows land right after it, so one pass down the
        // rows opens them all.
        let mut next = 0;
        loop {
            let closed = inner.app.tree().and_then(|tree| {
                tree.rows()
                    .iter()
                    .enumerate()
                    .skip(next)
                    .find(|(_, row)| {
                        row.kind == app_core::EntryKind::Folder && row.expanded == Some(false)
                    })
                    .map(|(index, _)| index)
            });
            let Some(closed) = closed else { break };
            inner.app.click_tree_row(closed, open_as(false));
            next = closed + 1;
        }
        snapshot::file_tree(&inner.app)
    }

    /// The window's open tabs.
    pub fn tabs(&self) -> Vec<TabSnapshot> {
        let mut inner = self.lock();
        inner.app.poll();
        tabs_snapshot(&mut inner)
    }

    /// Show the tab `tab_id`.
    pub fn activate_tab(&self, tab_id: u64) -> Result<Vec<TabSnapshot>, MobileError> {
        let mut inner = self.lock();
        let tab = tab(&inner, tab_id)?;
        inner.app.activate_tab(tab);
        Ok(tabs_snapshot(&mut inner))
    }

    /// Close the tab `tab_id`, saving its note first when it has unsaved
    /// edits.
    pub fn close_tab(&self, tab_id: u64) -> Result<Vec<TabSnapshot>, MobileError> {
        let mut inner = self.lock();
        let tab = tab(&inner, tab_id)?;
        inner.app.close_tab(tab);
        let deadline = Instant::now() + SAVE_TIMEOUT;
        loop {
            inner.app.poll();
            if inner.app.tabs().iter().all(|open| open.id() != tab) {
                break;
            }
            if let Some(prompt) = inner.app.unsaved_prompt() {
                return Err(MobileError::Core {
                    code: "save_failed".to_owned(),
                    message: prompt.message.clone(),
                });
            }
            if Instant::now() >= deadline {
                return Err(MobileError::Timeout {
                    message: "The tab didn't close in time.".to_owned(),
                });
            }
            thread::sleep(Duration::from_millis(5));
        }
        Ok(tabs_snapshot(&mut inner))
    }

    /// Open the file at `relative_path`, which may be a note, a PDF or
    /// image tab, or a file the system opens. `kept` opens a kept tab
    /// instead of the preview tab.
    pub fn open_file(
        &self,
        relative_path: String,
        kept: bool,
    ) -> Result<OpenFileResult, MobileError> {
        let mut inner = self.lock();
        let before = inner.app.notice().cloned();
        let how = open_as(kept);
        inner.app.open_file(&relative_path, how);
        open_result(&mut inner, &relative_path, before)
    }

    /// Activate a row of the file tree: open or close a folder, or open a
    /// file. Returns the opened file's projection when the row is a file.
    pub fn activate_tree_row(
        &self,
        row_index: u32,
        kept: bool,
    ) -> Result<Option<OpenFileResult>, MobileError> {
        let mut inner = self.lock();
        let row = {
            let tree = inner.app.tree().ok_or_else(|| MobileError::NotReady {
                message: "Open a workspace first.".to_owned(),
            })?;
            tree.rows()
                .get(usize::try_from(row_index).unwrap_or(usize::MAX))
                .cloned()
                .ok_or_else(|| MobileError::InvalidInput {
                    message: "That file tree row doesn't exist.".to_owned(),
                })?
        };
        let before = inner.app.notice().cloned();
        inner.app.click_tree_row(
            usize::try_from(row_index).unwrap_or(usize::MAX),
            open_as(kept),
        );
        if row.kind == app_core::EntryKind::Folder {
            return Ok(None);
        }
        open_result(&mut inner, &row.relative_path, before).map(Some)
    }

    /// The note open in `tab_id`, when that tab shows a readable note.
    pub fn note(&self, tab_id: u64) -> Option<NoteSnapshot> {
        let mut inner = self.lock();
        let tab = inner.tabs.resolve(tab_id)?;
        let id = inner.tabs.id(tab);
        snapshot::note(&inner.app, id, tab)
    }

    /// Update the note in `tab_id` to `text` without waiting for its
    /// autosave. Call [`MobileApp::save_note`] to write it durably.
    pub fn edit_note(&self, tab_id: u64, text: String) -> Result<NoteSnapshot, MobileError> {
        let mut inner = self.lock();
        let tab = tab(&inner, tab_id)?;
        let version = inner.next_version(tab);
        inner.app.edit_note(tab, version, &text, Instant::now());
        let id = inner.tabs.id(tab);
        snapshot::note(&inner.app, id, tab).ok_or_else(|| MobileError::Core {
            code: "note_unavailable".to_owned(),
            message: "That note isn't open in an editor.".to_owned(),
        })
    }

    /// Replace the note's text and wait until the durable, revision-checked
    /// write finishes. `expected_revision` must match the note's current
    /// revision from the snapshot; another app's edit that conflicts with
    /// this text returns a `revision_conflict` error.
    pub fn save_note(
        &self,
        tab_id: u64,
        text: String,
        expected_revision: String,
    ) -> Result<NoteSnapshot, MobileError> {
        let mut inner = self.lock();
        let tab = tab(&inner, tab_id)?;
        {
            let session = inner.app.note(tab).ok_or_else(|| MobileError::Core {
                code: "note_unavailable".to_owned(),
                message: "That note isn't open in an editor.".to_owned(),
            })?;
            if session.revision() != expected_revision {
                return Err(MobileError::Core {
                    code: "revision_conflict".to_owned(),
                    message: "The note changed since you opened it. Reload the note and try again."
                        .to_owned(),
                });
            }
        }
        let live = inner
            .app
            .note(tab)
            .is_some_and(|session| session.text_mode().is_some());
        let version = inner.next_version(tab);
        inner.app.edit_note(tab, version, &text, Instant::now());
        if !live {
            inner.app.save_note_now(tab);
        }
        let deadline = Instant::now() + SAVE_TIMEOUT;
        loop {
            inner.app.poll();
            let Some(session) = inner.app.note(tab) else {
                return Err(MobileError::Core {
                    code: "note_unavailable".to_owned(),
                    message: "The note closed while saving.".to_owned(),
                });
            };
            if let Some(conflict) = session.conflict() {
                return Err(MobileError::Core {
                    code: "revision_conflict".to_owned(),
                    message: conflict.problem().map_or_else(
                        || "The file changed in another app. Reload it and try again.".to_owned(),
                        str::to_owned,
                    ),
                });
            }
            if session.is_deleted() {
                let message = session.restore_problem().unwrap_or(
                    "The file was moved or deleted outside Noura. Reopen the note to restore it.",
                );
                return Err(MobileError::Core {
                    code: "note_missing".to_owned(),
                    message: message.to_owned(),
                });
            }
            if let Some(problem) = session.save_problem() {
                return Err(MobileError::Core {
                    code: "save_failed".to_owned(),
                    message: problem.reason.clone(),
                });
            }
            if !session.is_saving() && !session.is_unsaved() {
                break;
            }
            if Instant::now() >= deadline {
                return Err(MobileError::Timeout {
                    message: "The note didn't finish saving in time.".to_owned(),
                });
            }
            thread::sleep(Duration::from_millis(5));
        }
        let id = inner.tabs.id(tab);
        snapshot::note(&inner.app, id, tab).ok_or_else(|| MobileError::Core {
            code: "note_unavailable".to_owned(),
            message: "The note isn't open in an editor.".to_owned(),
        })
    }

    /// Whether the file at `relative_path` is text the desktop opens, other
    /// than a note.
    pub fn is_plain_text(&self, relative_path: String) -> bool {
        local_core::is_plain_text_path(&relative_path)
    }

    /// Where the links in the note at `relative_path` lead.
    pub fn note_links(&self, relative_path: String) -> Option<Arc<crate::MobileNoteLinks>> {
        let links = self.lock().app.links_from(&relative_path)?;
        Some(Arc::new(crate::MobileNoteLinks { links }))
    }

    /// Read a file's metadata, properties and body through `app-core`.
    pub fn read_note_details(&self, relative_path: String) -> Result<NoteDetails, MobileError> {
        let inner = self.lock();
        let workspace = inner.workspace()?;
        let item = workspace.read_item_at(&relative_path).map_err(core_error)?;
        Ok(note_details(item))
    }

    /// Update a managed note's title, body and properties against
    /// `expected_revision`, durably through `app-core`.
    pub fn update_note_details(
        &self,
        id: String,
        expected_revision: String,
        title: Option<String>,
        body: Option<String>,
        properties: Vec<PropertyUpdate>,
    ) -> Result<NoteDetails, MobileError> {
        let mut properties_map = std::collections::BTreeMap::new();
        for property in properties {
            let value = match property.value_json {
                Some(json) => serde_json::from_str::<Value>(&json).map_err(|error| {
                    MobileError::InvalidInput {
                        message: format!(
                            "The property \u{201c}{}\u{201d} isn't valid JSON: {error}",
                            property.name
                        ),
                    }
                })?,
                None => Value::Null,
            };
            properties_map.insert(property.name, value);
        }
        let mut inner = self.lock();
        let updated = {
            let workspace = inner.workspace()?;
            workspace
                .update_note(
                    &id,
                    &NoteChanges {
                        title,
                        body,
                        properties: properties_map,
                        expected_revision,
                    },
                )
                .map_err(core_error)?
        };
        inner.app.rescan();
        inner.app.poll();
        Ok(note_details(updated))
    }

    /// Create an empty managed note in `folder` (`None` uses the current
    /// tree selection), select it and open it in a kept tab.
    pub fn new_note(&self, folder: Option<String>) -> Result<OpenFileResult, MobileError> {
        let mut inner = self.lock();
        require_workspace(&inner)?;
        inner.app.new_note(folder.as_deref());
        if let Some(error) = problem_notice(&inner.app) {
            return Err(error);
        }
        let path = inner
            .app
            .active_tab()
            .and_then(|tab| tab.file().map(|file| file.relative_path.clone()))
            .ok_or_else(|| MobileError::Core {
                code: "note_not_created".to_owned(),
                message: "Noura didn't open the new note.".to_owned(),
            })?;
        open_result_now(&mut inner, &path)
    }

    /// Create a managed note with a chosen title and body, through
    /// `app-core`, and refresh the tree.
    pub fn create_named_note(
        &self,
        folder: String,
        title: String,
        body: String,
    ) -> Result<NoteDetails, MobileError> {
        let mut inner = self.lock();
        let item = {
            let workspace = inner.workspace()?;
            workspace
                .create_named_note(&folder, &title, &body)
                .map_err(core_error)?
        };
        inner.app.rescan();
        inner.app.poll();
        Ok(note_details(item))
    }

    /// Create a folder in `folder` (`None` uses the current tree
    /// selection), name it `name` when given, or leave the default name
    /// in the inline rename state.
    pub fn create_folder(
        &self,
        folder: Option<String>,
        name: Option<String>,
    ) -> Result<FileTreeSnapshot, MobileError> {
        let mut inner = self.lock();
        require_workspace(&inner)?;
        inner.app.new_folder(folder.as_deref());
        if let Some(error) = problem_notice(&inner.app) {
            return Err(error);
        }
        match name {
            Some(name) if !name.trim().is_empty() => {
                inner.app.finish_rename(&name);
                if let Some(error) = problem_notice(&inner.app) {
                    return Err(error);
                }
            }
            _ => inner.app.cancel_rename(),
        }
        inner.app.poll();
        Ok(snapshot::file_tree(&inner.app))
    }

    /// Rename a file or folder, keeping a managed note's stable ID and a
    /// Markdown file's `.md`.
    pub fn rename_item(
        &self,
        relative_path: String,
        name: String,
    ) -> Result<FileTreeSnapshot, MobileError> {
        let mut inner = self.lock();
        require_workspace(&inner)?;
        inner.app.start_rename(&relative_path);
        let started = inner
            .app
            .renaming()
            .is_some_and(|rename| rename.relative_path == relative_path);
        if !started {
            return Err(MobileError::InvalidInput {
                message: format!("{relative_path} isn't in the file tree."),
            });
        }
        inner.app.finish_rename(&name);
        if let Some(error) = problem_notice(&inner.app) {
            return Err(error);
        }
        inner.app.poll();
        Ok(snapshot::file_tree(&inner.app))
    }

    /// Move a file or folder into `folder` (`""` is the top of the
    /// workspace).
    pub fn move_item(
        &self,
        relative_path: String,
        folder: String,
    ) -> Result<FileTreeSnapshot, MobileError> {
        let mut inner = self.lock();
        require_workspace(&inner)?;
        inner.app.move_into(&relative_path, &folder);
        if let Some(error) = problem_notice(&inner.app) {
            return Err(error);
        }
        inner.app.poll();
        Ok(snapshot::file_tree(&inner.app))
    }

    /// Move a file or folder to the trash. A folder asks for confirmation
    /// first: call again with `confirmed` true after showing the returned
    /// prompt.
    pub fn delete_item(
        &self,
        relative_path: String,
        confirmed: bool,
    ) -> Result<DeleteOutcome, MobileError> {
        let mut inner = self.lock();
        require_workspace(&inner)?;
        if !confirmed && let Some(question) = inner.app.trash_question(&relative_path) {
            return Ok(DeleteOutcome {
                deleted: false,
                needs_confirmation: Some(ConfirmationPrompt {
                    title: question,
                    message: String::new(),
                }),
            });
        }
        inner.app.trash(&relative_path);
        if let Some(error) = problem_notice(&inner.app) {
            return Err(error);
        }
        inner.app.poll();
        Ok(DeleteOutcome {
            deleted: true,
            needs_confirmation: None,
        })
    }

    /// The confirmation prompt a delete would ask, if any.
    pub fn trash_question(&self, relative_path: String) -> Option<ConfirmationPrompt> {
        let inner = self.lock();
        inner
            .app
            .trash_question(&relative_path)
            .map(|question| ConfirmationPrompt {
                title: question,
                message: String::new(),
            })
    }

    /// Full-text search through `local-core`'s rebuildable SQLite index.
    pub fn search(&self, request: SearchRequest) -> Result<SearchResults, MobileError> {
        let inner = self.lock();
        let workspace = inner.workspace()?;
        let limit = request.limit.unwrap_or(DEFAULT_SEARCH_LIMIT);
        let offset = request.offset.unwrap_or(0);
        let query = SearchQuery {
            text: request.text,
            object_type: request.object_type,
            folder: request.folder.unwrap_or_default(),
            tag: request.tag.unwrap_or_default(),
        };
        let hits = workspace
            .search_page(
                &query,
                usize::try_from(offset).unwrap_or(usize::MAX),
                usize::try_from(limit).unwrap_or(usize::MAX),
            )
            .map_err(core_error)?;
        let total = workspace.search_count(&query).map_err(core_error)?;
        Ok(SearchResults {
            hits: hits
                .into_iter()
                .map(|hit| SearchHitSnapshot {
                    relative_path: hit.relative_path,
                    title: hit.title,
                    object_type: hit.object_type,
                    folder: hit.folder,
                    snippet: hit.snippet,
                })
                .collect(),
            total: u32::try_from(total).unwrap_or(u32::MAX),
            offset,
            limit,
        })
    }

    /// The object types the workspace index holds, for search filters.
    pub fn search_types(&self) -> Result<Vec<String>, MobileError> {
        let inner = self.lock();
        inner.workspace()?.search_types().map_err(core_error)
    }

    /// Rank files by name as Quick Open does.
    pub fn quick_open(
        &self,
        query: String,
        limit: Option<u32>,
    ) -> Result<Vec<QuickOpenMatchSnapshot>, MobileError> {
        let mut inner = self.lock();
        require_workspace(&inner)?;
        Ok(snapshot::quick_open(
            &mut inner.app,
            &query,
            limit.unwrap_or(30),
        ))
    }

    /// Recent items across files and enabled plugins, newest first.
    pub fn search_recents(
        &self,
        limit: Option<u32>,
        kind: Option<String>,
    ) -> Result<Vec<UnifiedSearchItemSnapshot>, MobileError> {
        let mut inner = self.lock();
        inner.app.poll();
        let workspace = inner.workspace()?;
        let max_items = usize::try_from(limit.unwrap_or(60))
            .unwrap_or(60)
            .clamp(1, 200);
        let filter_kind = normalize_search_kind(kind.as_deref());
        let lang = inner.app.lang();
        let enabled = enabled_plugin_ids(&inner.app);
        let mut items: Vec<UnifiedSearchItemSnapshot> = Vec::new();

        if (filter_kind.is_none() || matches!(filter_kind, Some("note" | "attachment")))
            && let Ok(files) = workspace.recent_file_summaries(max_items)
        {
            for file in files {
                let lower = file.relative_path.to_lowercase();
                let is_note = lower.ends_with(".md") || lower.ends_with(".markdown");
                let item_kind = if is_note { "note" } else { "attachment" };
                if filter_kind.is_some_and(|wanted| wanted != item_kind) {
                    continue;
                }
                let updated_at = jiff::Timestamp::from_nanosecond(i128::from(file.mtime_ns))
                    .ok()
                    .map(|ts| ts.to_string());
                items.push(UnifiedSearchItemSnapshot {
                    id: format!("{item_kind}:{}", file.relative_path),
                    kind: item_kind.to_owned(),
                    title: file_title(&file.relative_path),
                    detail: parent_folder(&file.relative_path, lang),
                    snippet: None,
                    relative_path: file.relative_path,
                    object_id: None,
                    updated_at,
                    color: None,
                });
            }
        }

        if enabled.contains("tasks")
            && (filter_kind.is_none() || filter_kind == Some("task"))
            && let Ok(summaries) = workspace.object_summaries_of_type("task")
        {
            for summary in summaries {
                items.push(UnifiedSearchItemSnapshot {
                    id: format!("task:{}", summary.id),
                    kind: "task".to_owned(),
                    title: summary_title(&summary),
                    detail: task_search_detail(&summary, lang),
                    snippet: None,
                    relative_path: summary.relative_path,
                    object_id: Some(summary.id),
                    updated_at: summary.updated.or(summary.created),
                    color: None,
                });
            }
        }

        if enabled.contains("calendar")
            && (filter_kind.is_none() || filter_kind == Some("event"))
            && let Ok(summaries) = workspace.object_summaries_of_type("event")
        {
            for summary in summaries {
                items.push(UnifiedSearchItemSnapshot {
                    id: format!("event:{}", summary.id),
                    kind: "event".to_owned(),
                    title: summary_title(&summary),
                    detail: event_search_detail(&summary, lang),
                    snippet: None,
                    relative_path: summary.relative_path,
                    object_id: Some(summary.id),
                    updated_at: summary.updated.or(summary.created),
                    color: None,
                });
            }
        }

        if enabled.contains("projects")
            && (filter_kind.is_none() || filter_kind == Some("project"))
            && let Ok(summaries) = workspace.object_summaries_of_type("project")
        {
            for summary in summaries {
                items.push(UnifiedSearchItemSnapshot {
                    id: format!("project:{}", summary.id),
                    kind: "project".to_owned(),
                    title: summary_title(&summary),
                    detail: project_search_detail(&summary, lang),
                    snippet: None,
                    relative_path: summary.relative_path,
                    object_id: Some(summary.id),
                    updated_at: summary.updated.or(summary.created),
                    color: None,
                });
            }
        }

        if enabled.contains("chat") && (filter_kind.is_none() || filter_kind == Some("chat")) {
            let chat_paths: HashMap<String, local_core::ObjectSummary> = workspace
                .object_summaries_of_type("chat")
                .unwrap_or_default()
                .into_iter()
                .map(|summary| (summary.id.clone(), summary))
                .collect();
            if let Ok(chats) = inner.app.plain_chats() {
                for chat in chats {
                    let summary = chat_paths.get(&chat.id);
                    let updated_at =
                        (!chat.updated.is_empty())
                            .then_some(chat.updated)
                            .or_else(|| {
                                summary
                                    .and_then(|s| s.updated.clone().or_else(|| s.created.clone()))
                            });
                    let title = if chat.title.trim().is_empty() {
                        lang.pick("New chat", "Nouveau chat", "Nuevo chat")
                            .to_owned()
                    } else {
                        chat.title
                    };
                    items.push(UnifiedSearchItemSnapshot {
                        id: format!("chat:{}", chat.id),
                        kind: "chat".to_owned(),
                        title,
                        detail: String::new(),
                        snippet: None,
                        relative_path: summary.map(|s| s.relative_path.clone()).unwrap_or_default(),
                        object_id: Some(chat.id),
                        updated_at,
                        color: None,
                    });
                }
            }
        }

        if enabled.contains("orbs") && (filter_kind.is_none() || filter_kind == Some("orb")) {
            let orb_summaries: HashMap<String, local_core::ObjectSummary> = workspace
                .object_summaries_of_type("orb")
                .unwrap_or_default()
                .into_iter()
                .map(|summary| (summary.id.clone(), summary))
                .collect();
            let waiting = inner.app.ai_waiting_approvals();
            if let Ok(orbs) = inner.app.orbs() {
                for orb in orbs.iter().filter(|orb| orb.id != DEFAULT_ORB_ID) {
                    let enriched = enrich_orb_snapshot(&inner.app, orb, &waiting);
                    let summary = orb_summaries.get(&orb.id);
                    let updated_at = enriched.last_activity_at.clone().or_else(|| {
                        summary.and_then(|s| s.updated.clone().or_else(|| s.created.clone()))
                    });
                    items.push(UnifiedSearchItemSnapshot {
                        id: format!("orb:{}", orb.id),
                        kind: "orb".to_owned(),
                        title: orb.title.clone(),
                        detail: orb_search_detail(&enriched, lang),
                        snippet: None,
                        relative_path: summary.map(|s| s.relative_path.clone()).unwrap_or_default(),
                        object_id: Some(orb.id.clone()),
                        updated_at,
                        color: orb.color.clone(),
                    });
                }
            }
        }

        items.sort_by(|lhs, rhs| {
            sort_timestamp(rhs.updated_at.as_deref())
                .cmp(&sort_timestamp(lhs.updated_at.as_deref()))
                .then_with(|| lhs.title.to_lowercase().cmp(&rhs.title.to_lowercase()))
        });
        items.truncate(max_items);
        Ok(items)
    }

    /// Unified search across workspace files and enabled plugin objects.
    pub fn search_unified(
        &self,
        query: String,
        kind: Option<String>,
        limit: Option<u32>,
    ) -> Result<Vec<UnifiedSearchItemSnapshot>, MobileError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return self.search_recents(limit, kind);
        }
        let mut inner = self.lock();
        inner.app.poll();
        let quick_hits = snapshot::quick_open(&mut inner.app, trimmed, 30);
        let workspace = inner.workspace()?;
        let max_items = usize::try_from(limit.unwrap_or(60))
            .unwrap_or(60)
            .clamp(1, 200);
        let filter_kind = normalize_search_kind(kind.as_deref());
        let lang = inner.app.lang();
        let enabled = enabled_plugin_ids(&inner.app);
        let query_lower = trimmed.to_lowercase();

        let task_summaries: HashMap<String, local_core::ObjectSummary> = workspace
            .object_summaries_of_type("task")
            .unwrap_or_default()
            .into_iter()
            .map(|summary| (summary.id.clone(), summary))
            .collect();
        let event_summaries: HashMap<String, local_core::ObjectSummary> = workspace
            .object_summaries_of_type("event")
            .unwrap_or_default()
            .into_iter()
            .map(|summary| (summary.id.clone(), summary))
            .collect();
        let project_summaries: HashMap<String, local_core::ObjectSummary> = workspace
            .object_summaries_of_type("project")
            .unwrap_or_default()
            .into_iter()
            .map(|summary| (summary.id.clone(), summary))
            .collect();
        let chat_summaries: HashMap<String, local_core::ObjectSummary> = workspace
            .object_summaries_of_type("chat")
            .unwrap_or_default()
            .into_iter()
            .map(|summary| (summary.id.clone(), summary))
            .collect();
        let orb_summaries: HashMap<String, local_core::ObjectSummary> = workspace
            .object_summaries_of_type("orb")
            .unwrap_or_default()
            .into_iter()
            .map(|summary| (summary.id.clone(), summary))
            .collect();

        let plain_chats: HashMap<String, String> = inner
            .app
            .plain_chats()
            .unwrap_or_default()
            .into_iter()
            .map(|chat| (chat.id, chat.title))
            .collect();
        let waiting = inner.app.ai_waiting_approvals();
        let orbs: Vec<(plugin_host::AiOrb, OrbSummarySnapshot)> = inner
            .app
            .orbs()
            .unwrap_or_default()
            .into_iter()
            .filter(|orb| orb.id != DEFAULT_ORB_ID)
            .map(|orb| {
                let enriched = enrich_orb_snapshot(&inner.app, &orb, &waiting);
                (orb, enriched)
            })
            .collect();
        let orb_by_id: HashMap<String, (&plugin_host::AiOrb, &OrbSummarySnapshot)> = orbs
            .iter()
            .map(|(orb, enriched)| (orb.id.clone(), (orb, enriched)))
            .collect();
        let orb_id_by_thread: HashMap<String, String> = orbs
            .iter()
            .filter_map(|(orb, _)| orb.thread.clone().map(|thread| (thread, orb.id.clone())))
            .collect();

        let mut path_index: HashMap<String, (&'static str, String)> = HashMap::new();
        for summary in task_summaries.values() {
            path_index.insert(summary.relative_path.clone(), ("task", summary.id.clone()));
        }
        for summary in event_summaries.values() {
            path_index.insert(summary.relative_path.clone(), ("event", summary.id.clone()));
        }
        for summary in project_summaries.values() {
            path_index.insert(
                summary.relative_path.clone(),
                ("project", summary.id.clone()),
            );
        }
        for summary in chat_summaries.values() {
            path_index.insert(summary.relative_path.clone(), ("chat", summary.id.clone()));
        }
        for summary in orb_summaries.values() {
            path_index.insert(summary.relative_path.clone(), ("orb", summary.id.clone()));
        }
        let mut chat_by_folder: HashMap<String, String> = HashMap::new();
        for summary in chat_summaries.values() {
            if let Some(parent) = summary.relative_path.rsplit_once('/').map(|(p, _)| p) {
                chat_by_folder.insert(parent.to_owned(), summary.id.clone());
            }
        }

        let mut items: Vec<UnifiedSearchItemSnapshot> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut push_item = |item: UnifiedSearchItemSnapshot| {
            if filter_kind.is_some_and(|wanted| wanted != item.kind) {
                return;
            }
            if seen.insert(item.id.clone()) {
                items.push(item);
            }
        };

        let make_chat_or_orb =
            |chat_id: &str, snippet: Option<String>| -> Option<UnifiedSearchItemSnapshot> {
                if let Some(orb_id) = orb_id_by_thread.get(chat_id) {
                    if !enabled.contains("orbs") {
                        return None;
                    }
                    let (orb, enriched) = orb_by_id.get(orb_id)?;
                    let summary = orb_summaries.get(orb_id);
                    return Some(UnifiedSearchItemSnapshot {
                        id: format!("orb:{orb_id}"),
                        kind: "orb".to_owned(),
                        title: orb.title.clone(),
                        detail: orb_search_detail(enriched, lang),
                        snippet,
                        relative_path: summary.map(|s| s.relative_path.clone()).unwrap_or_default(),
                        object_id: Some(orb_id.clone()),
                        updated_at: enriched.last_activity_at.clone().or_else(|| {
                            summary.and_then(|s| s.updated.clone().or_else(|| s.created.clone()))
                        }),
                        color: orb.color.clone(),
                    });
                }
                if !enabled.contains("chat") {
                    return None;
                }
                let title = plain_chats.get(chat_id)?.clone();
                let summary = chat_summaries.get(chat_id)?;
                Some(UnifiedSearchItemSnapshot {
                    id: format!("chat:{chat_id}"),
                    kind: "chat".to_owned(),
                    title,
                    detail: String::new(),
                    snippet,
                    relative_path: summary.relative_path.clone(),
                    object_id: Some(chat_id.to_owned()),
                    updated_at: summary.updated.clone().or_else(|| summary.created.clone()),
                    color: None,
                })
            };

        let resolve_managed = |kind_tag: &str,
                               object_id: &str,
                               snippet: Option<String>|
         -> Option<UnifiedSearchItemSnapshot> {
            match kind_tag {
                "task" if enabled.contains("tasks") => {
                    let summary = task_summaries.get(object_id)?;
                    Some(UnifiedSearchItemSnapshot {
                        id: format!("task:{object_id}"),
                        kind: "task".to_owned(),
                        title: summary_title(summary),
                        detail: task_search_detail(summary, lang),
                        snippet,
                        relative_path: summary.relative_path.clone(),
                        object_id: Some(object_id.to_owned()),
                        updated_at: summary.updated.clone().or_else(|| summary.created.clone()),
                        color: None,
                    })
                }
                "event" if enabled.contains("calendar") => {
                    let summary = event_summaries.get(object_id)?;
                    Some(UnifiedSearchItemSnapshot {
                        id: format!("event:{object_id}"),
                        kind: "event".to_owned(),
                        title: summary_title(summary),
                        detail: event_search_detail(summary, lang),
                        snippet,
                        relative_path: summary.relative_path.clone(),
                        object_id: Some(object_id.to_owned()),
                        updated_at: summary.updated.clone().or_else(|| summary.created.clone()),
                        color: None,
                    })
                }
                "project" if enabled.contains("projects") => {
                    let summary = project_summaries.get(object_id)?;
                    Some(UnifiedSearchItemSnapshot {
                        id: format!("project:{object_id}"),
                        kind: "project".to_owned(),
                        title: summary_title(summary),
                        detail: project_search_detail(summary, lang),
                        snippet,
                        relative_path: summary.relative_path.clone(),
                        object_id: Some(object_id.to_owned()),
                        updated_at: summary.updated.clone().or_else(|| summary.created.clone()),
                        color: None,
                    })
                }
                "chat" => make_chat_or_orb(object_id, snippet),
                "orb" if enabled.contains("orbs") && object_id != DEFAULT_ORB_ID => {
                    let (orb, enriched) = orb_by_id.get(object_id)?;
                    let summary = orb_summaries.get(object_id);
                    Some(UnifiedSearchItemSnapshot {
                        id: format!("orb:{object_id}"),
                        kind: "orb".to_owned(),
                        title: orb.title.clone(),
                        detail: orb_search_detail(enriched, lang),
                        snippet,
                        relative_path: summary.map(|s| s.relative_path.clone()).unwrap_or_default(),
                        object_id: Some(object_id.to_owned()),
                        updated_at: enriched.last_activity_at.clone().or_else(|| {
                            summary.and_then(|s| s.updated.clone().or_else(|| s.created.clone()))
                        }),
                        color: orb.color.clone(),
                    })
                }
                _ => None,
            }
        };

        // 1. Quick Open name matches first.
        for hit in quick_hits {
            if let Some((kind_tag, object_id)) = path_index.get(&hit.relative_path) {
                if let Some(item) = resolve_managed(kind_tag, object_id, None) {
                    push_item(item);
                }
                continue;
            }
            // A chat's messages and runs are its own files, and the chat
            // itself is the result.
            if hit
                .relative_path
                .match_indices('/')
                .any(|(end, _)| chat_by_folder.contains_key(&hit.relative_path[..end]))
            {
                continue;
            }
            let lower = hit.relative_path.to_lowercase();
            let item_kind = if lower.ends_with(".md") || lower.ends_with(".markdown") {
                "note"
            } else {
                "attachment"
            };
            push_item(UnifiedSearchItemSnapshot {
                id: format!("{item_kind}:{}", hit.relative_path),
                kind: item_kind.to_owned(),
                title: hit.name,
                detail: if hit.folder.is_empty() {
                    lang.pick("Workspace", "Espace de travail", "Espacio de trabajo")
                        .to_owned()
                } else {
                    hit.folder
                },
                snippet: None,
                relative_path: hit.relative_path,
                object_id: None,
                updated_at: None,
                color: None,
            });
        }

        // 2. Full-text index hits across all managed objects and files.
        let search_query = SearchQuery {
            text: trimmed.to_owned(),
            object_type: None,
            folder: String::new(),
            tag: String::new(),
        };
        if let Ok(hits) = workspace.search_page(&search_query, 0, 80) {
            for hit in hits {
                let snippet = (!hit.snippet.trim().is_empty()).then_some(hit.snippet);
                match hit.object_type.as_deref() {
                    Some("chat-message") => {
                        if let Some(chat_id) =
                            chat_id_from_message_path(&hit.relative_path, &chat_by_folder)
                            && let Some(item) = make_chat_or_orb(chat_id, snippet)
                        {
                            push_item(item);
                        }
                    }
                    Some(kind_tag @ ("task" | "event" | "project" | "chat" | "orb")) => {
                        if let Some(object_id) = hit.object_id.as_deref()
                            && let Some(item) = resolve_managed(kind_tag, object_id, snippet)
                        {
                            push_item(item);
                        }
                    }
                    Some("folder") => {
                        push_item(UnifiedSearchItemSnapshot {
                            id: format!("folder:{}", hit.relative_path),
                            kind: "folder".to_owned(),
                            title: hit.title,
                            detail: if hit.folder.is_empty() {
                                lang.pick("Workspace", "Espace de travail", "Espacio de trabajo")
                                    .to_owned()
                            } else {
                                hit.folder
                            },
                            snippet,
                            relative_path: hit.relative_path,
                            object_id: hit.object_id,
                            updated_at: None,
                            color: None,
                        });
                    }
                    Some(other) if other != "note" => {
                        // Skip internal managed types (orb-run, calendar, etc.).
                        continue;
                    }
                    _ => {
                        if let Some((kind_tag, object_id)) = path_index.get(&hit.relative_path) {
                            if let Some(item) = resolve_managed(kind_tag, object_id, snippet) {
                                push_item(item);
                            }
                            continue;
                        }
                        let lower = hit.relative_path.to_lowercase();
                        let item_kind = if lower.ends_with(".md")
                            || lower.ends_with(".markdown")
                            || hit.object_type.as_deref() == Some("note")
                        {
                            "note"
                        } else {
                            "attachment"
                        };
                        push_item(UnifiedSearchItemSnapshot {
                            id: format!("{item_kind}:{}", hit.relative_path),
                            kind: item_kind.to_owned(),
                            title: hit.title,
                            detail: if hit.folder.is_empty() {
                                lang.pick("Workspace", "Espace de travail", "Espacio de trabajo")
                                    .to_owned()
                            } else {
                                hit.folder
                            },
                            snippet,
                            relative_path: hit.relative_path,
                            object_id: hit.object_id,
                            updated_at: None,
                            color: None,
                        });
                    }
                }
            }
        }

        // 3. Direct case-insensitive fallback matches for Orbs and plain Chats.
        if enabled.contains("orbs") {
            for (orb, enriched) in &orbs {
                if orb.title.to_lowercase().contains(&query_lower)
                    || enriched
                        .last_message_preview
                        .as_deref()
                        .is_some_and(|preview| preview.to_lowercase().contains(&query_lower))
                {
                    let summary = orb_summaries.get(&orb.id);
                    push_item(UnifiedSearchItemSnapshot {
                        id: format!("orb:{}", orb.id),
                        kind: "orb".to_owned(),
                        title: orb.title.clone(),
                        detail: orb_search_detail(enriched, lang),
                        snippet: None,
                        relative_path: summary.map(|s| s.relative_path.clone()).unwrap_or_default(),
                        object_id: Some(orb.id.clone()),
                        updated_at: enriched.last_activity_at.clone().or_else(|| {
                            summary.and_then(|s| s.updated.clone().or_else(|| s.created.clone()))
                        }),
                        color: orb.color.clone(),
                    });
                }
            }
        }
        if enabled.contains("chat") {
            for summary in chat_summaries.values() {
                if let Some(title) = plain_chats.get(&summary.id)
                    && title.to_lowercase().contains(&query_lower)
                {
                    push_item(UnifiedSearchItemSnapshot {
                        id: format!("chat:{}", summary.id),
                        kind: "chat".to_owned(),
                        title: title.clone(),
                        detail: String::new(),
                        snippet: None,
                        relative_path: summary.relative_path.clone(),
                        object_id: Some(summary.id.clone()),
                        updated_at: summary.updated.clone().or_else(|| summary.created.clone()),
                        color: None,
                    });
                }
            }
        }

        items.truncate(max_items);
        Ok(items)
    }

    /// The Inbox: greeting, Waiting for you, Needs attention, plugin
    /// sections and Recent notes.
    pub fn inbox(&self) -> InboxSnapshot {
        let mut inner = self.lock();
        inner.app.poll();
        snapshot::inbox(&inner.app)
    }

    /// Settings' sections, preferences and account/sync summary.
    pub fn settings(&self) -> SettingsSnapshot {
        let mut inner = self.lock();
        inner.app.poll();
        snapshot::settings(&inner.app)
    }

    /// The plugin rows: installed on this device or enabled in the open
    /// workspace.
    pub fn plugins(&self) -> Vec<PluginSnapshot> {
        let mut inner = self.lock();
        inner.app.poll();
        snapshot::plugins(&inner.app)
    }

    /// The plugins that ship with the app package, with whether each is
    /// installed, enabled and running.
    pub fn shipped_plugins(&self) -> Vec<ShippedPluginSnapshot> {
        let mut inner = self.lock();
        inner.app.poll();
        snapshot::shipped_plugins(&inner.app)
    }

    /// Point the plugins service at the bundled plugins folder in the app
    /// package.
    pub fn set_shipped_plugins(&self, folder_path: String) -> Vec<ShippedPluginSnapshot> {
        let mut inner = self.lock();
        inner.app.set_shipped_plugins(PathBuf::from(folder_path));
        inner.app.poll();
        snapshot::shipped_plugins(&inner.app)
    }

    /// Carry out a Settings > Plugins action for the plugin `id`.
    pub fn act_on_plugin(&self, id: String, action: PluginAction) -> Result<bool, MobileError> {
        let mut inner = self.lock();
        let ok = inner.app.act_on_plugin(&id, core_plugin_action(action));
        inner.app.poll();
        Ok(ok)
    }

    /// Open Settings, optionally on one section.
    pub fn open_settings(&self, section_id: Option<String>) -> SettingsSnapshot {
        let mut inner = self.lock();
        match section_id {
            Some(id) => inner.app.open_settings_at(&id),
            None => inner.app.open_settings(),
        }
        snapshot::settings(&inner.app)
    }

    /// Close Settings.
    pub fn close_settings(&self) {
        let mut inner = self.lock();
        inner.app.close_settings();
    }

    /// Show the Settings section `id`.
    pub fn select_settings_section(&self, id: String) -> SettingsSnapshot {
        let mut inner = self.lock();
        inner.app.select_settings_section(&id);
        snapshot::settings(&inner.app)
    }

    /// Search Settings' sections.
    pub fn set_settings_query(&self, query: String) -> SettingsSnapshot {
        let mut inner = self.lock();
        inner.app.set_settings_query(&query);
        snapshot::settings(&inner.app)
    }

    pub fn set_appearance(&self, appearance: Appearance) -> PreferencesSnapshot {
        let mut inner = self.lock();
        inner.app.set_appearance(match appearance {
            Appearance::Light => CoreAppearance::Light,
            Appearance::Dark => CoreAppearance::Dark,
            Appearance::MatchSystem => CoreAppearance::MatchSystem,
        });
        snapshot::preferences(&inner.app)
    }

    pub fn language_choice(&self) -> LanguageChoice {
        let inner = self.lock();
        match inner.app.language_choice() {
            CoreLanguageChoice::System => LanguageChoice::System,
            CoreLanguageChoice::En => LanguageChoice::En,
            CoreLanguageChoice::Fr => LanguageChoice::Fr,
            CoreLanguageChoice::Es => LanguageChoice::Es,
        }
    }

    pub fn set_language(&self, choice: LanguageChoice) -> String {
        let mut inner = self.lock();
        inner.app.set_language(match choice {
            LanguageChoice::System => CoreLanguageChoice::System,
            LanguageChoice::En => CoreLanguageChoice::En,
            LanguageChoice::Fr => CoreLanguageChoice::Fr,
            LanguageChoice::Es => CoreLanguageChoice::Es,
        });
        inner.app.poll();
        inner.app.effective_locale()
    }

    pub fn effective_locale(&self) -> String {
        let inner = self.lock();
        inner.app.effective_locale()
    }

    pub fn set_text_size(&self, text_size: TextSize) -> PreferencesSnapshot {
        let mut inner = self.lock();
        inner.app.set_text_size(match text_size {
            TextSize::Small => CoreTextSize::Small,
            TextSize::Default => CoreTextSize::Default,
            TextSize::Large => CoreTextSize::Large,
        });
        snapshot::preferences(&inner.app)
    }

    pub fn set_line_width(&self, line_width: LineWidth) -> PreferencesSnapshot {
        let mut inner = self.lock();
        inner.app.set_line_width(match line_width {
            LineWidth::Narrow => CoreLineWidth::Narrow,
            LineWidth::Default => CoreLineWidth::Default,
            LineWidth::Full => CoreLineWidth::Full,
        });
        snapshot::preferences(&inner.app)
    }

    pub fn set_spell_check(&self, on: bool) -> PreferencesSnapshot {
        let mut inner = self.lock();
        inner.app.set_spell_check(on);
        snapshot::preferences(&inner.app)
    }

    pub fn zoom_in(&self) -> PreferencesSnapshot {
        let mut inner = self.lock();
        inner.app.zoom_in();
        snapshot::preferences(&inner.app)
    }

    pub fn zoom_out(&self) -> PreferencesSnapshot {
        let mut inner = self.lock();
        inner.app.zoom_out();
        snapshot::preferences(&inner.app)
    }

    pub fn actual_size(&self) -> PreferencesSnapshot {
        let mut inner = self.lock();
        inner.app.actual_size();
        snapshot::preferences(&inner.app)
    }

    /// Orbs threads and messages. Returns an unavailable projection until
    /// the mobile kernel exposes Orbs (Phase 3/4).
    pub fn orbs(&self) -> OrbsSnapshot {
        snapshot::orbs()
    }

    /// Send a message to an Orb. Unavailable until the mobile kernel
    /// exposes Orbs (Phase 3/4).
    pub fn send_orb_message(
        &self,
        _orb_id: String,
        _message: String,
    ) -> Result<OrbMessageSummary, MobileError> {
        Err(MobileError::Unsupported {
            message: snapshot::orbs()
                .reason
                .unwrap_or_else(|| "Orbs are not available on mobile yet.".to_owned()),
        })
    }

    /// Permanently delete the signed-in account on the sync server while
    /// leaving local workspace files intact on this device.
    pub fn delete_account(&self) {
        let inner = self.lock();
        inner.app.delete_account();
    }

    /// Plain Chat threads in the open workspace (excluding Orb threads).
    pub fn chat_threads(&self) -> Result<Vec<ChatThreadSnapshot>, MobileError> {
        let mut inner = self.lock();
        inner.app.poll();
        let chats = inner.app.plain_chats().map_err(core_error)?;
        Ok(chats
            .into_iter()
            .map(|chat| ChatThreadSnapshot {
                id: chat.id,
                title: chat.title,
                updated_at: chat.updated,
            })
            .collect())
    }

    /// Messages of a plain Chat thread (user and assistant turns).
    pub fn chat_messages(&self, chat_id: String) -> Result<Vec<ChatMessageSnapshot>, MobileError> {
        let mut inner = self.lock();
        inner.app.poll();
        let (_, messages) = inner.app.read_ai_chat(&chat_id).map_err(core_error)?;
        Ok(messages
            .into_iter()
            .filter_map(|message| {
                let role = match message.kind {
                    plugin_host::AiMessageKind::User => "user",
                    plugin_host::AiMessageKind::Assistant => "assistant",
                    _ => return None,
                };
                if message.content.trim().is_empty()
                    && !matches!(message.status, plugin_host::AiMessageStatus::InProgress)
                {
                    return None;
                }
                let status = match message.status {
                    plugin_host::AiMessageStatus::InProgress => "in_progress",
                    plugin_host::AiMessageStatus::Completed => "completed",
                    plugin_host::AiMessageStatus::Interrupted => "interrupted",
                    plugin_host::AiMessageStatus::Cancelled => "cancelled",
                    plugin_host::AiMessageStatus::Failed => "failed",
                };
                Some(ChatMessageSnapshot {
                    id: message.id,
                    thread_id: chat_id.clone(),
                    role: role.to_owned(),
                    status: status.to_owned(),
                    text: message.content,
                    created_at: message.created,
                })
            })
            .collect())
    }

    /// Start a new plain Chat thread.
    pub fn create_chat(&self) -> Result<ChatThreadSnapshot, MobileError> {
        let mut inner = self.lock();
        let chat = inner.app.create_ai_chat().map_err(core_error)?;
        inner.app.poll();
        Ok(ChatThreadSnapshot {
            id: chat.id,
            title: chat.title,
            updated_at: chat.updated,
        })
    }

    /// Send a message in a plain Chat thread using the configured BYOK provider.
    pub fn send_chat_message(&self, chat_id: String, message: String) -> Result<(), MobileError> {
        let mut inner = self.lock();
        inner
            .app
            .send_ai_chat_message(&chat_id, &message)
            .map_err(core_error)?;
        inner.app.poll();
        Ok(())
    }

    /// What the Sync & Account screens show.
    pub fn account_snapshot(&self) -> AccountSnapshot {
        let mut inner = self.lock();
        inner.app.poll();
        snapshot::account_screen(&inner.app)
    }

    /// Carry out an action on the Sync & Account screens.
    pub fn account_action(&self, action: AccountAction) -> Result<(), MobileError> {
        let mut inner = self.lock();
        match action {
            AccountAction::Download { workspace, folder } => {
                let workspace = parse_id(&workspace)?;
                inner
                    .app
                    .download_workspace(workspace, PathBuf::from(folder));
                return Ok(());
            }
            AccountAction::DownloadInvited { folder } => {
                inner.app.download_invited(PathBuf::from(folder));
                return Ok(());
            }
            other => {
                let core = core_account_action(other)?;
                inner.app.account_action(core);
            }
        }
        Ok(())
    }

    /// What the open workspace's sync screen shows.
    pub fn sync_snapshot(&self) -> SyncSnapshot {
        let mut inner = self.lock();
        inner.app.poll();
        let lang = inner.app.lang();
        let screen = inner.app.folder_sync();
        let standing = if screen.standing() == app_core::folder_sync::Standing::Problem
            && let Some(error) = screen.last_error.as_ref().or(screen.over_plan.as_ref())
        {
            app_core::copy::message_here(app_core::Platform::Ios, lang, error)
        } else {
            app_core::copy::message_here(app_core::Platform::Ios, lang, &screen.standing_in(lang))
        };
        let last_synced = inner.app.last_synced(&screen);
        snapshot::sync_screen(&screen, lang, standing, last_synced)
    }

    /// Carry out an action on the Workspace sync screen.
    pub fn sync_action(&self, action: SyncAction) -> Result<(), MobileError> {
        let inner = self.lock();
        if let Some(core) = core_sync_action(action, &inner.app.folder_sync())? {
            inner.app.folder_sync_action(core);
        }
        Ok(())
    }

    /// Foreground rescan and sync wakeup for returning to the app and
    /// `BGAppRefreshTask`: flush finished writes, reconcile external file
    /// changes, and let the sync thread run a round now.
    pub fn background_refresh(&self) -> AppSnapshot {
        let snapshot = {
            let mut inner = self.lock();
            inner.app.poll();
            inner.app.rescan();
            inner.app.poll();
            {
                let Inner { app, tabs, .. } = &mut *inner;
                snapshot::app_snapshot(app, &self.config, tabs)
            }
        };
        self.account.wake();
        snapshot
    }

    /// Ask sync to save what you typed in synced notes to disk now, as when
    /// Noura goes to the background or the system ends it. It returns at
    /// once; poll [`MobileTypingSave::on_disk`] for the answer. The call
    /// doesn't take the window's lock, so a waiting save can't hold up the app.
    pub fn save_typing(&self) -> Arc<MobileTypingSave> {
        Arc::new(MobileTypingSave {
            save: self.account.save_typing(),
        })
    }

    /// Ask for the note in `tab_id` to enter text mode. Returns the
    /// collaboration document once the sync thread has answered, or `None`
    /// while it waits or when the note can't enter text mode.
    pub fn take_note_document(
        &self,
        tab_id: u64,
        shown: String,
    ) -> Result<Option<Arc<MobileTextDocument>>, MobileError> {
        let mut inner = self.lock();
        let tab = tab(&inner, tab_id)?;
        inner.app.poll();
        let document = inner.app.take_note_document(tab, &shown);
        let rid = inner
            .app
            .note(tab)
            .and_then(|session| session.text_mode())
            .map(|rid| rid.to_hex())
            .unwrap_or_default();
        Ok(document.map(|document| {
            Arc::new(MobileTextDocument {
                rid,
                document: Mutex::new(document),
            })
        }))
    }

    /// Whether the note in `tab_id` just stopped living in its `document`.
    /// `shown` is the text the editor shows, which first takes the last
    /// changes the document made. The caller should then drop its document
    /// handle and reload the note's text.
    pub fn take_note_left(
        &self,
        tab_id: u64,
        document: Arc<MobileTextDocument>,
        shown: String,
    ) -> bool {
        let mut inner = self.lock();
        let Ok(tab) = tab(&inner, tab_id) else {
            return false;
        };
        let version = inner.next_version(tab);
        inner.app.take_note_left(tab, || {
            let text = document
                .poll()
                .into_iter()
                .fold(shown, |text, splice| spliced(&text, &splice));
            (version, text)
        })
    }

    /// Tell sync where this editor's selection sits in the note, in UTF-16
    /// units of the note's text.
    pub fn set_note_selection(
        &self,
        tab_id: u64,
        anchor: u32,
        head: u32,
        typing: bool,
    ) -> Result<(), MobileError> {
        let inner = self.lock();
        let tab = tab(&inner, tab_id)?;
        inner.app.set_note_selections(
            tab,
            vec![app_core::sync::workspace::presence::SelectionRange { anchor, head }],
            typing,
        );
        Ok(())
    }

    /// The collaborators' cursors in the note open in `tab_id`.
    pub fn note_cursors(&self, tab_id: u64) -> Result<Vec<NoteCursorSnapshot>, MobileError> {
        let mut inner = self.lock();
        let tab = tab(&inner, tab_id)?;
        inner.app.poll();
        Ok(inner
            .app
            .note_cursors(tab)
            .into_iter()
            .map(|cursor| NoteCursorSnapshot {
                device: cursor.device.to_hex(),
                color: cursor.color,
                active: cursor.active,
                selections: cursor
                    .selections
                    .into_iter()
                    .map(|range| NoteCursorRangeSnapshot {
                        anchor: range.anchor,
                        head: range.head,
                    })
                    .collect(),
            })
            .collect())
    }

    /// The Members section of the open synced workspace.
    pub fn members_snapshot(&self) -> MembersSnapshot {
        let mut inner = self.lock();
        inner.app.poll();
        let screen = inner.app.members();
        snapshot::members_screen(&screen, inner.app.lang())
    }

    /// Carry out an action in the Members section.
    pub fn members_action(&self, action: MembersAction) -> Result<(), MobileError> {
        let inner = self.lock();
        if let Some(core) = core_members_action(action, &inner.app.members())? {
            inner.app.members_action(core);
        }
        Ok(())
    }

    /// The rail pages the running plugins add.
    pub fn plugin_pages(&self) -> Vec<PluginPageSnapshot> {
        let mut inner = self.lock();
        inner.app.poll();
        snapshot::plugin_pages(&inner.app)
    }

    /// The Settings pages the running plugins add.
    pub fn plugin_settings_pages(&self) -> Vec<PluginSettingsPageSnapshot> {
        let mut inner = self.lock();
        inner.app.poll();
        snapshot::plugin_settings_pages(&inner.app)
    }

    /// The Inbox sections the running plugins add, with their views.
    pub fn plugin_inbox_sections(&self) -> Vec<PluginInboxSectionSnapshot> {
        let mut inner = self.lock();
        inner.app.poll();
        snapshot::plugin_inbox_sections(&inner.app)
    }

    /// The view of the plugin rail page `page_id`.
    pub fn plugin_page_view(&self, page_id: String) -> Option<PluginViewSnapshot> {
        let mut inner = self.lock();
        inner.app.poll();
        inner
            .app
            .plugin_frame()
            .page(&page_id)
            .map(snapshot::plugin_view)
    }

    /// The sidebar section view of the plugin rail page `page_id`.
    pub fn plugin_sidebar_view(&self, page_id: String) -> Option<PluginViewSnapshot> {
        let mut inner = self.lock();
        inner.app.poll();
        inner
            .app
            .plugin_frame()
            .sidebar(&page_id)
            .map(snapshot::plugin_view)
    }

    /// The view of the plugin Settings section `section_id`.
    pub fn plugin_settings_view(&self, section_id: String) -> Option<PluginViewSnapshot> {
        let mut inner = self.lock();
        inner.app.poll();
        inner
            .app
            .plugin_frame()
            .settings(&section_id)
            .map(snapshot::plugin_view)
    }

    /// The view of the plugin Inbox section `section_id` of `plugin_id`.
    pub fn plugin_inbox_section_view(
        &self,
        plugin_id: String,
        section_id: String,
    ) -> Option<PluginViewSnapshot> {
        let mut inner = self.lock();
        inner.app.poll();
        inner
            .app
            .plugin_frame()
            .inbox_section(&plugin_id, &section_id)
            .map(snapshot::plugin_view)
    }

    /// The properties panel view of the object open in `tab_id`, when a
    /// plugin owns its type.
    pub fn plugin_panel_view(&self, tab_id: u64) -> Option<PluginViewSnapshot> {
        let mut inner = self.lock();
        inner.app.poll();
        let tab = tab(&inner, tab_id).ok()?;
        inner
            .app
            .plugin_panel(tab)
            .map(|view| snapshot::plugin_view(&Ok(view)))
    }

    /// Fetch the rows `start` to `start + count` of the virtual list
    /// `node_id` on the plugin page `page_id`.
    pub fn plugin_rows(
        &self,
        page_id: String,
        node_id: String,
        start: u32,
        count: u32,
    ) -> PluginRowsSnapshot {
        let mut inner = self.lock();
        inner.app.poll();
        let end = start.saturating_add(count);
        match inner.app.plugin_rows(&page_id, &node_id, start..end) {
            Ok(rows) => PluginRowsSnapshot {
                rows: rows
                    .iter()
                    .map(|row| row.as_ref().map(snapshot::plugin_virtual_row))
                    .collect(),
                error: None,
            },
            Err(error) => PluginRowsSnapshot {
                rows: Vec::new(),
                error: Some(error),
            },
        }
    }

    /// Send an event to the plugin that draws `place`. Text you typed goes
    /// `over` the one its field showed when you began. When that one changed
    /// elsewhere since, the newer text stays and a notice gives yours back.
    pub fn send_plugin_event(
        &self,
        place: PluginPlaceSnapshot,
        event: PluginEventSnapshot,
        over: Option<String>,
    ) -> Result<(), MobileError> {
        let event = core_plugin_event(event);
        let mut inner = self.lock();
        let tabs: HashMap<u64, app_core::TabId> = inner.tabs.entries().collect();
        let place = core_plugin_place(place, &tabs)?;
        inner.app.send_plugin_text(&place, &event, over.as_deref());
        inner.app.poll();
        Ok(())
    }

    /// What Orbs Home shows: running and recently finished runs, schedules,
    /// suggestions and where a new run can start.
    pub fn orbs_home(&self) -> Result<OrbsHomeSnapshot, MobileError> {
        let mut inner = self.lock();
        inner.app.poll();
        let platform = inner.app.platform();
        snapshot::orbs_home(&inner.app, platform).map_err(core_error)
    }

    /// The workspace's custom Orbs (excludes the legacy Default Orb),
    /// enriched with each Orb's latest message preview, activity timestamp,
    /// active run status, and pending approval flag.
    pub fn orbs_list(&self) -> Result<Vec<OrbSummarySnapshot>, MobileError> {
        let mut inner = self.lock();
        inner.app.poll();
        let orbs = inner.app.orbs().map_err(core_error)?;
        let waiting = inner.app.ai_waiting_approvals();
        Ok(orbs
            .iter()
            // Exclude the legacy Default Orb (`workspace_format::orb::DEFAULT_ORB_ID`).
            .filter(|orb| orb.id != "orb_00000000000000000000000000")
            .map(|orb| enrich_orb_snapshot(&inner.app, orb, &waiting))
            .collect())
    }

    /// The Orb `orb_id`'s runs, newest first.
    pub fn orb_runs(
        &self,
        orb_id: String,
        limit: Option<u32>,
    ) -> Result<Vec<OrbRunSnapshot>, MobileError> {
        let mut inner = self.lock();
        inner.app.poll();
        let runs = inner
            .app
            .orb_runs(&orb_id, limit.unwrap_or(50))
            .map_err(core_error)?;
        Ok(runs.iter().map(snapshot::orb_run_snapshot).collect())
    }

    /// What the run `run_id` shows: its bar, thread, plan, files and
    /// sources.
    pub fn read_run_view(&self, run_id: String) -> Result<RunViewSnapshot, MobileError> {
        let mut inner = self.lock();
        inner.app.poll();
        let view = inner.app.read_run_view(&run_id).map_err(core_error)?;
        Ok(snapshot::run_view_snapshot(&view))
    }

    /// Send `message` to the Orb `orb_id` in its thread.
    pub fn send_to_orb(&self, orb_id: String, message: String) -> Result<(), MobileError> {
        let mut inner = self.lock();
        inner
            .app
            .send_to_orb(&orb_id, &message)
            .map_err(core_error)?;
        inner.app.poll();
        Ok(())
    }

    /// Create an Orb named `title`.
    pub fn create_orb(&self, title: String) -> Result<OrbSummarySnapshot, MobileError> {
        self.create_orb_with_template(title, OrbTemplateKind::Blank)
    }

    /// Create a new Orb from a starter template (`Blank` or `DailyBriefing`).
    pub fn create_orb_with_template(
        &self,
        title: String,
        template: OrbTemplateKind,
    ) -> Result<OrbSummarySnapshot, MobileError> {
        let mut inner = self.lock();
        let core_template = match template {
            OrbTemplateKind::Blank => app_core::OrbTemplate::Blank,
            OrbTemplateKind::DailyBriefing => app_core::OrbTemplate::DailyBriefing,
        };
        let orb = inner
            .app
            .create_orb_with_template(&title, core_template)
            .map_err(core_error)?;
        inner.app.poll();
        Ok(snapshot::orb_snapshot(&orb))
    }

    /// Pending self-extension proposals staged by plain Chat (`propose_change`).
    pub fn proposals(&self) -> Vec<ProposalSnapshot> {
        let mut inner = self.lock();
        inner.app.poll();
        inner
            .app
            .proposals()
            .into_iter()
            .map(proposal_snapshot)
            .collect()
    }

    /// Apply a staged self-extension proposal to the workspace.
    pub fn approve_proposal(&self, id: String) -> Result<ProposalSnapshot, MobileError> {
        let mut inner = self.lock();
        let proposal = inner.app.approve_proposal(&id).map_err(core_error)?;
        inner.app.poll();
        Ok(proposal_snapshot(proposal))
    }

    /// Discard a staged self-extension proposal without writing to disk.
    pub fn discard_proposal(&self, id: String) -> Result<(), MobileError> {
        let mut inner = self.lock();
        inner.app.discard_proposal(&id).map_err(core_error)?;
        inner.app.poll();
        Ok(())
    }

    /// The AI providers this device can connect to with a key.
    pub fn ai_provider_choices(&self) -> Vec<AiProviderChoiceSnapshot> {
        let mut inner = self.lock();
        inner.app.poll();
        snapshot::ai_provider_choices(&inner.app)
    }

    /// Connect `provider_id` from the catalog with `key` and return the
    /// saved provider's ID.
    pub fn connect_ai_provider(
        &self,
        provider_id: String,
        key: String,
    ) -> Result<String, MobileError> {
        let mut inner = self.lock();
        let id = inner
            .app
            .connect_ai_provider(&provider_id, &key)
            .map_err(core_error)?;
        inner.app.poll();
        Ok(id)
    }

    /// Disconnect the saved provider `provider`: the answers that use it
    /// stop, and it goes with its key.
    pub fn disconnect_ai_provider(&self, provider: String) -> Result<(), MobileError> {
        let mut inner = self.lock();
        inner
            .app
            .disconnect_ai_provider(&provider)
            .map_err(core_error)?;
        inner.app.poll();
        Ok(())
    }

    /// Whether a plugin asked for the settings that connect a provider since
    /// the last call, as its Connect and Change key buttons do.
    pub fn take_provider_request(&self) -> bool {
        let mut inner = self.lock();
        inner.app.poll();
        let asked = inner.app.settings().is_some_and(|settings| {
            settings.section == app_core::settings_section::PLUGINS
                && settings.plugin_details.is_some()
        });
        if asked {
            inner.app.close_settings();
        }
        asked
    }

    /// Stop the running run `run_id`.
    pub fn stop_ai_run(&self, run_id: String) -> Result<(), MobileError> {
        let mut inner = self.lock();
        inner.app.stop_ai_run(&run_id).map_err(core_error)?;
        inner.app.poll();
        Ok(())
    }

    /// Tool calls waiting for the user's approval, newest first.
    pub fn waiting_tool_approvals(&self) -> Vec<ToolApprovalSnapshot> {
        let mut inner = self.lock();
        inner.app.poll();
        inner
            .app
            .ai_waiting_approvals()
            .into_iter()
            .map(|prompt| ToolApprovalSnapshot {
                run_id: prompt.run,
                chat_id: prompt.chat,
                call_id: prompt.call,
                title: prompt.title,
                heading: prompt.heading,
                orb: prompt.orb,
                run_title: prompt.run_title,
                plugin_name: prompt.plugin_name,
                detail_lines: prompt
                    .details
                    .into_iter()
                    .filter_map(|detail| match detail {
                        app_core::AiToolDetail::Link(url)
                        | app_core::AiToolDetail::MarkedLink { url, .. } => {
                            (!url.is_empty()).then_some(url)
                        }
                        app_core::AiToolDetail::Command(line)
                        | app_core::AiToolDetail::MarkedCommand { line, .. } => {
                            (!line.is_empty()).then_some(line)
                        }
                        app_core::AiToolDetail::Text(text)
                        | app_core::AiToolDetail::MarkedText { text, .. }
                        | app_core::AiToolDetail::Sentence(text) => {
                            (!text.is_empty()).then_some(text)
                        }
                        app_core::AiToolDetail::Field { label, value }
                        | app_core::AiToolDetail::MarkedField { label, value, .. } => {
                            if value.is_empty() {
                                None
                            } else if label.is_empty() {
                                Some(value)
                            } else {
                                Some(format!("{label}: {value}"))
                            }
                        }
                    })
                    .collect(),
            })
            .collect()
    }

    /// Allow once, allow for the rest of the run, or deny a pending tool call approval.
    pub fn answer_tool_approval(
        &self,
        run_id: String,
        call_id: String,
        decision: ToolApprovalDecision,
    ) -> Result<(), MobileError> {
        let mut inner = self.lock();
        inner.app.poll();
        if let Some(prompt) = inner
            .app
            .ai_waiting_approvals()
            .into_iter()
            .find(|prompt| prompt.run == run_id && prompt.call == call_id)
        {
            let scope = match decision {
                ToolApprovalDecision::Once => Some(app_core::approvals::ApprovalScope::Once),
                ToolApprovalDecision::Run => Some(app_core::approvals::ApprovalScope::Run),
                ToolApprovalDecision::Deny => None,
            };
            inner
                .app
                .answer_ai_approval(&prompt, scope)
                .map_err(core_error)?;
            inner.app.poll();
        }
        Ok(())
    }

    /// Let the waiting run `run_id` continue with another budget.
    pub fn continue_ai_run(&self, run_id: String) -> Result<(), MobileError> {
        let mut inner = self.lock();
        inner.app.continue_ai_run(&run_id).map_err(core_error)?;
        inner.app.poll();
        Ok(())
    }

    /// Undo the workspace files the run `run_id` changed.
    pub fn undo_ai_run(&self, run_id: String) -> Result<(), MobileError> {
        let mut inner = self.lock();
        inner.app.undo_ai_run(&run_id).map_err(core_error)?;
        inner.app.poll();
        Ok(())
    }

    /// Open the review sheet of the Orb `orb_id` that waits for review.
    pub fn review_orb(&self, orb_id: String) -> Result<(), MobileError> {
        let mut inner = self.lock();
        inner.app.review_orb(&orb_id).map_err(core_error)?;
        inner.app.poll();
        Ok(())
    }

    /// What the open Orb review sheet shows.
    pub fn orb_review(&self) -> Option<OrbReviewSnapshot> {
        let mut inner = self.lock();
        inner.app.poll();
        inner.app.orb_review().as_ref().map(snapshot::orb_review)
    }

    /// Answer the review sheet of the Orb `orb_id`.
    pub fn answer_orb_review(&self, orb_id: String, approve: bool) -> Result<(), MobileError> {
        let mut inner = self.lock();
        inner
            .app
            .answer_orb_review(&orb_id, approve)
            .map_err(core_error)?;
        inner.app.poll();
        Ok(())
    }

    /// What the capability panel of the Orb `orb_id` shows.
    pub fn orb_capabilities(&self, orb_id: String) -> Result<OrbCapabilitiesSnapshot, MobileError> {
        let mut inner = self.lock();
        inner.app.poll();
        let capabilities = inner.app.orb_capabilities(&orb_id).map_err(core_error)?;
        Ok(snapshot::orb_capabilities(&capabilities))
    }

    /// Set how far the Orb `orb_id` goes before it asks. The default Orb's
    /// ID sets it for Chat.
    pub fn choose_access(
        &self,
        orb_id: String,
        access: AccessLevelSnapshot,
    ) -> Result<(), MobileError> {
        let level = match access {
            AccessLevelSnapshot::Ask => app_core::AccessLevel::Ask,
            AccessLevelSnapshot::Auto => app_core::AccessLevel::Auto,
            AccessLevelSnapshot::Full => app_core::AccessLevel::Full,
        };
        let mut inner = self.lock();
        inner
            .app
            .choose_orb_capability(&orb_id, &app_core::CapabilityChoice::Access(level))
            .map_err(core_error)?;
        inner.app.poll();
        Ok(())
    }

    /// Set where the Orb `orb_id` runs, to one of its `runs_on` places.
    pub fn choose_runs_on(&self, orb_id: String, place_id: String) -> Result<(), MobileError> {
        let mut inner = self.lock();
        inner
            .app
            .choose_orb_capability(&orb_id, &app_core::CapabilityChoice::RunsOn(place_id))
            .map_err(core_error)?;
        inner.app.poll();
        Ok(())
    }

    /// Where the message box `composer` of the plugin `plugin_id` attaches
    /// files, or none for a box that takes text alone.
    pub fn composer_attaches_to(&self, plugin_id: String, composer: String) -> Option<String> {
        self.lock().app.composer_attaches_to(&plugin_id, &composer)
    }

    /// The files attached to the unsent message to `to`.
    pub fn chat_attachments(&self, plugin_id: String, to: String) -> Vec<ChatAttachmentSnapshot> {
        let inner = self.lock();
        let files = inner.app.attachments(&plugin_id, &to);
        files.iter().map(snapshot::chat_attachment).collect()
    }

    /// Attach `data` as `name` to the unsent message to `to`. Nothing
    /// reaches the workspace until the message is sent.
    pub fn attach_to_chat(
        &self,
        plugin_id: String,
        to: String,
        name: String,
        data: Vec<u8>,
    ) -> Result<ChatAttachmentSnapshot, MobileError> {
        let mut inner = self.lock();
        inner
            .app
            .attach_bytes(&plugin_id, &to, &name, data)
            .map(|file| snapshot::chat_attachment(&file))
            .map_err(core_error)
    }

    /// Take the attachment `id` off the unsent message.
    pub fn remove_chat_attachment(&self, plugin_id: String, id: String) {
        self.lock().app.remove_attachment(&plugin_id, &id);
    }

    /// The bytes of a workspace attachment, for a native image or PDF
    /// viewer.
    pub fn read_attachment(&self, relative_path: String) -> Result<Vec<u8>, MobileError> {
        let mut inner = self.lock();
        inner.app.poll();
        inner
            .app
            .read_attachment(&relative_path)
            .map_err(core_error)
    }

    /// Add a new attachment named `name` in `folder` through the workspace
    /// engine and return the refreshed file tree.
    pub fn create_attachment(
        &self,
        folder: String,
        name: String,
        data: Vec<u8>,
    ) -> Result<FileTreeSnapshot, MobileError> {
        let mut inner = self.lock();
        inner
            .app
            .create_attachment(&folder, &name, &data)
            .map_err(core_error)?;
        inner.app.poll();
        Ok(snapshot::file_tree(&inner.app))
    }

    /// Open an `http` or `https` link through the platform bridge, with
    /// `app-core`'s validation.
    pub fn open_url(&self, url: String) -> Result<(), MobileError> {
        let mut inner = self.lock();
        let before = inner.app.notice().cloned();
        inner.app.open_link(&url);
        if let Some(notice) = inner.app.notice()
            && notice.kind == app_core::NoticeKind::Problem
            && Some(notice) != before.as_ref()
        {
            return Err(MobileError::Core {
                code: "open_link_failed".to_owned(),
                message: notice.message.clone(),
            });
        }
        Ok(())
    }

    /// Put plain text on the clipboard through the platform bridge.
    pub fn copy_text(&self, text: String) {
        self.platform.copy_text(text);
    }

    /// Share a file in the open workspace by its workspace-relative path.
    /// The path is checked so links and traversal can't escape the
    /// workspace.
    pub fn share_file(&self, relative_path: String) -> Result<String, MobileError> {
        let inner = self.lock();
        let workspace = inner.workspace()?;
        let root = canonical_root(Path::new(workspace.root()))?;
        let relative = validated_relative(&relative_path)?;
        let target = root.join(&relative);
        let target = std::fs::canonicalize(&target).map_err(|_| MobileError::Core {
            code: "file_missing".to_owned(),
            message: format!("{relative_path} isn't in the workspace anymore."),
        })?;
        if !target.starts_with(&root) {
            return Err(MobileError::InvalidInput {
                message: "Noura only shares files inside this workspace.".to_owned(),
            });
        }
        if !target.is_file() {
            return Err(MobileError::InvalidInput {
                message: "Noura can only share a file.".to_owned(),
            });
        }
        let path = target.to_str().ok_or_else(|| MobileError::InvalidInput {
            message: "This file's path can't be represented as text.".to_owned(),
        })?;
        self.platform.share_file(path.to_owned());
        Ok(path.to_owned())
    }

    /// Save every open note and wait for pending durable writes, as the
    /// app does before it goes to the background or exits.
    pub fn flush(&self) -> Result<(), MobileError> {
        let mut inner = self.lock();
        let writes = inner.app.pending_writes().clone();
        if !inner.app.save_before_suspension() {
            return Err(MobileError::Core {
                code: "save_failed".to_owned(),
                message: "A note couldn't save. Keep Noura open and try again.".to_owned(),
            });
        }
        writes.flush().map_err(|failure| MobileError::Core {
            code: "write_failed".to_owned(),
            message: failure.message,
        })?;
        inner.app.poll();
        Ok(())
    }
}

impl MobileApp {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn snapshot_locked(&self, inner: &mut Inner) -> AppSnapshot {
        inner.app.poll();
        {
            let Inner { app, tabs, .. } = &mut *inner;
            snapshot::app_snapshot(app, &self.config, tabs)
        }
    }

    fn wait_for_workspace(
        &self,
        inner: &mut Inner,
        target: Option<&Path>,
        workspace_id: Option<&str>,
    ) -> Result<(), MobileError> {
        let deadline = Instant::now() + OPEN_TIMEOUT;
        loop {
            inner.app.poll();
            if let Some(workspace) = inner.app.workspace() {
                // Until the new one opens, the one it replaced is still open.
                let matches_target = target.is_some_and(|target| {
                    same_folder(Path::new(workspace.root()), target) && workspace.is_there()
                });
                let matches_id = workspace_id.is_some_and(|id| workspace.id() == id);
                if matches_target || matches_id {
                    return Ok(());
                }
            }
            if let Some(notice) = inner.app.notice()
                && notice.kind == app_core::NoticeKind::Problem
            {
                return Err(MobileError::Core {
                    code: "open_failed".to_owned(),
                    message: notice.message.clone(),
                });
            }
            if Instant::now() >= deadline {
                return Err(opening_timeout(inner));
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
}

/// Wait for the workspace the launch reopens. The app drops a request to open
/// another one until then.
fn settle(inner: &mut Inner) -> Result<(), MobileError> {
    let deadline = Instant::now() + OPEN_TIMEOUT;
    loop {
        inner.app.poll();
        if !matches!(inner.app.screen(), app_core::Screen::Loading) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(opening_timeout(inner));
        }
        thread::sleep(Duration::from_millis(5));
    }
}

/// The error of a workspace that took too long to open.
fn opening_timeout(inner: &Inner) -> MobileError {
    MobileError::Timeout {
        message: inner
            .app
            .lang()
            .pick(
                "The workspace took too long to open.",
                "L’espace de travail a mis trop de temps à s’ouvrir.",
                "El espacio de trabajo tardó demasiado en abrirse.",
            )
            .to_owned(),
    }
}

fn tabs_snapshot(inner: &mut MutexGuard<'_, Inner>) -> Vec<TabSnapshot> {
    let Inner { app, tabs, .. } = &mut **inner;
    snapshot::tabs(app, tabs)
}

fn deadline(timeout_ms: Option<u32>, default: Duration) -> Instant {
    let duration = timeout_ms.map_or(default, |ms| Duration::from_millis(u64::from(ms)));
    Instant::now() + duration
}

fn parse_folder(path: &str) -> Result<PathBuf, MobileError> {
    if path.trim().is_empty() {
        return Err(MobileError::InvalidInput {
            message: "The folder path is empty.".to_owned(),
        });
    }
    Ok(PathBuf::from(path))
}

fn same_folder(left: &Path, right: &Path) -> bool {
    if left == right {
        return true;
    }
    match (std::fs::canonicalize(left), std::fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

fn core_error(error: AppError) -> MobileError {
    MobileError::Core {
        code: error.code,
        message: error.message,
    }
}

fn problem_notice(app: &App) -> Option<MobileError> {
    app.notice()
        .filter(|notice| notice.kind == app_core::NoticeKind::Problem)
        .map(|notice| MobileError::Core {
            code: "action_failed".to_owned(),
            message: notice.message.clone(),
        })
}

fn require_workspace(inner: &Inner) -> Result<(), MobileError> {
    if inner.app.workspace().is_some() {
        Ok(())
    } else {
        Err(MobileError::NotReady {
            message: "Open a workspace first.".to_owned(),
        })
    }
}

fn tab(inner: &Inner, tab_id: u64) -> Result<app_core::TabId, MobileError> {
    inner
        .tabs
        .resolve(tab_id)
        .ok_or_else(|| MobileError::InvalidInput {
            message: "That tab isn't open.".to_owned(),
        })
}

fn open_as(kept: bool) -> OpenAs {
    if kept { OpenAs::Kept } else { OpenAs::Preview }
}

const DEFAULT_ORB_ID: &str = "orb_00000000000000000000000000";

fn enabled_plugin_ids(app: &App) -> HashSet<String> {
    app.plugins()
        .iter()
        .filter(|plugin| plugin.enabled)
        .map(|plugin| plugin.id.clone())
        .collect()
}

fn normalize_search_kind(kind: Option<&str>) -> Option<&'static str> {
    match kind.map(|value| value.trim().to_lowercase()).as_deref() {
        Some("note") => Some("note"),
        Some("folder") => Some("folder"),
        Some("attachment") => Some("attachment"),
        Some("task") => Some("task"),
        Some("event") => Some("event"),
        Some("project") => Some("project"),
        Some("chat") => Some("chat"),
        Some("orb") => Some("orb"),
        _ => None,
    }
}

fn file_title(relative_path: &str) -> String {
    let name = relative_path.rsplit('/').next().unwrap_or(relative_path);
    let lower = name.to_lowercase();
    if lower.ends_with(".markdown") {
        name[..name.len() - 9].to_owned()
    } else if lower.ends_with(".md") {
        name[..name.len() - 3].to_owned()
    } else {
        name.to_owned()
    }
}

fn parent_folder(relative_path: &str, lang: Lang) -> String {
    match relative_path.rsplit_once('/') {
        Some((folder, _)) if !folder.is_empty() => folder.to_owned(),
        _ => lang
            .pick("Workspace", "Espace de travail", "Espacio de trabajo")
            .to_owned(),
    }
}

fn summary_title(summary: &local_core::ObjectSummary) -> String {
    if summary.title.trim().is_empty() {
        file_title(&summary.relative_path)
    } else {
        summary.title.clone()
    }
}

fn short_date_label(raw: &str, lang: Lang) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() >= 10
        && let Ok(date) = trimmed[..10].parse::<jiff::civil::Date>()
    {
        if trimmed.len() > 10
            && trimmed.contains('T')
            && let Ok(ts) = trimmed.parse::<jiff::Timestamp>()
        {
            let dt = ts.to_zoned(jiff::tz::TimeZone::UTC);
            let day_label = lang.format_short_date(dt.month(), dt.day());
            return Some(format!("{day_label}, {:02}:{:02}", dt.hour(), dt.minute()));
        }
        return Some(lang.format_short_date(date.month(), date.day()));
    }
    None
}

fn task_search_detail(summary: &local_core::ObjectSummary, lang: Lang) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(due) = summary.properties.get("due").and_then(Value::as_str)
        && let Some(formatted) = short_date_label(due, lang)
    {
        parts.push(match lang {
            Lang::En => format!("Due {formatted}"),
            Lang::Fr => format!("Éch. {formatted}"),
            Lang::Es => format!("Vence {formatted}"),
        });
    }
    if let Some(status) = summary.properties.get("status").and_then(Value::as_str) {
        let lower = status.trim().to_lowercase();
        if lower == "done" || lower == "completed" {
            parts.push(lang.pick("Done", "Terminée", "Hecha").to_owned());
        } else if !lower.is_empty() && lower != "todo" && lower != "to do" && lower != "open" {
            let mut chars = status.trim().chars();
            if let Some(first) = chars.next() {
                parts.push(first.to_uppercase().collect::<String>() + chars.as_str());
            }
        }
    }
    parts.join(" · ")
}

fn event_search_detail(summary: &local_core::ObjectSummary, lang: Lang) -> String {
    summary
        .properties
        .get("start")
        .and_then(Value::as_str)
        .and_then(|raw| short_date_label(raw, lang))
        .unwrap_or_default()
}

fn project_search_detail(summary: &local_core::ObjectSummary, lang: Lang) -> String {
    let Some(status) = summary.properties.get("status").and_then(Value::as_str) else {
        return String::new();
    };
    let trimmed = status.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let known = match trimmed {
        "planned" => lang.pick("Planned", "Planifié", "Planificado"),
        "active" => lang.pick("Active", "Actif", "Activo"),
        "on-hold" => lang.pick("On hold", "En pause", "En espera"),
        "completed" => lang.pick("Completed", "Terminé", "Completado"),
        "cancelled" => lang.pick("Cancelled", "Annulé", "Cancelado"),
        _ => "",
    };
    if !known.is_empty() {
        return known.to_owned();
    }
    let mut chars = trimmed.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn orb_search_detail(orb: &OrbSummarySnapshot, lang: Lang) -> String {
    if orb.has_pending_approval {
        return lang
            .pick(
                "Waiting for approval",
                "En attente d’approbation",
                "Esperando aprobación",
            )
            .to_owned();
    }
    if orb.active_run_status.as_deref() == Some("queued") {
        return snapshot::queued_label(lang).to_owned();
    }
    if orb.active_run_status.as_deref() == Some("running") {
        return lang.pick("Running…", "En cours…", "En curso…").to_owned();
    }
    if let Some(preview) = orb.last_message_preview.as_deref()
        && !preview.is_empty()
    {
        return preview.to_owned();
    }
    match orb.state.as_str() {
        "review" => lang
            .pick("Needs review", "À vérifier", "Por revisar")
            .to_owned(),
        "paused" => lang.pick("Paused", "En pause", "En pausa").to_owned(),
        "held" => lang.pick("Held", "Suspendu", "En espera").to_owned(),
        _ => String::new(),
    }
}

fn sort_timestamp(raw: Option<&str>) -> i128 {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return i128::MIN;
    };
    if let Ok(ts) = raw.parse::<jiff::Timestamp>() {
        return ts.as_nanosecond();
    }
    if raw.len() >= 10
        && let Ok(date) = raw[..10].parse::<jiff::civil::Date>()
        && let Ok(ts) = date.to_zoned(jiff::tz::TimeZone::UTC)
    {
        return ts.timestamp().as_nanosecond();
    }
    i128::MIN
}

fn chat_id_from_message_path<'a>(
    relative_path: &str,
    chat_by_folder: &'a HashMap<String, String>,
) -> Option<&'a str> {
    let folder = relative_path.rsplit_once('/')?.0;
    let messages_parent = folder.rsplit_once('/')?.0;
    let chat_folder = messages_parent.strip_suffix("/messages")?;
    chat_by_folder.get(chat_folder).map(String::as_str)
}

fn collapse_preview(text: &str) -> Option<String> {
    let single = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if single.is_empty() {
        return None;
    }
    let mut chars = single.chars();
    let truncated: String = chars.by_ref().take(140).collect();
    if chars.next().is_some() {
        Some(format!("{truncated}…"))
    } else {
        Some(truncated)
    }
}

fn proposal_snapshot(proposal: app_core::SelfExtensionProposal) -> ProposalSnapshot {
    ProposalSnapshot {
        id: proposal.id,
        run_id: proposal.run_id,
        chat_id: proposal.chat_id,
        path: proposal.path,
        kind: format!("{:?}", proposal.kind).to_lowercase(),
        diff: proposal.diff,
        since: proposal.since.to_string(),
    }
}

fn enrich_orb_snapshot(
    app: &App,
    orb: &plugin_host::AiOrb,
    waiting: &[app_core::AiToolPrompt],
) -> OrbSummarySnapshot {
    let mut snap = snapshot::orb_snapshot(orb);
    let runs = app.orb_runs(&orb.id, 10).unwrap_or_default();
    if let Some(active) = runs
        .iter()
        .find(|run| matches!(run.status, plugin_host::AiOrbRunStatus::Running))
    {
        let status = if active.status_label == "Queued for your computer" {
            "queued"
        } else {
            "running"
        };
        snap.active_run_status = Some(status.to_owned());
    }
    if let Some(run) = runs.iter().find(|run| !run.quiet) {
        snap.last_activity_at = run
            .finished
            .clone()
            .filter(|value| !value.is_empty())
            .or_else(|| (!run.started.is_empty()).then(|| run.started.clone()));
        if snap.last_message_preview.is_none()
            && let Some(title) = run.title.as_deref()
        {
            snap.last_message_preview = collapse_preview(title);
        }
    }
    if let Some(thread) = orb.thread.as_deref() {
        if let Ok((_, messages)) = app.read_ai_chat(thread)
            && let Some(last) = messages.iter().rev().find(|message| {
                matches!(
                    message.kind,
                    plugin_host::AiMessageKind::User | plugin_host::AiMessageKind::Assistant
                ) && !message.content.trim().is_empty()
            })
        {
            if let Some(preview) = collapse_preview(&last.content) {
                snap.last_message_preview = Some(preview);
            }
            if !last.created.is_empty() {
                snap.last_activity_at = Some(last.created.clone());
            }
        }
        snap.has_pending_approval = waiting
            .iter()
            .any(|prompt| prompt.chat == thread || prompt.orb == orb.title || prompt.orb == orb.id);
    } else {
        snap.has_pending_approval = waiting
            .iter()
            .any(|prompt| prompt.orb == orb.title || prompt.orb == orb.id);
    }
    snap
}

fn open_result(
    inner: &mut Inner,
    relative_path: &str,
    before: Option<app_core::Notice>,
) -> Result<OpenFileResult, MobileError> {
    let tab = inner
        .app
        .active_tab()
        .filter(|tab| {
            tab.file()
                .is_some_and(|file| file.relative_path == relative_path)
        })
        .or_else(|| {
            inner.app.tabs().iter().find(|tab| {
                tab.file()
                    .is_some_and(|file| file.relative_path == relative_path)
            })
        });
    let Some(tab) = tab else {
        if let Some(notice) = inner.app.notice()
            && notice.kind == app_core::NoticeKind::Problem
            && Some(notice) != before.as_ref()
        {
            return Err(MobileError::Core {
                code: "open_failed".to_owned(),
                message: notice.message.clone(),
            });
        }
        return Ok(OpenFileResult {
            tab: None,
            note: None,
            unreadable: None,
            opened_externally: true,
        });
    };
    let tab_id = tab.id();
    let ffi_id = inner.tabs.id(tab_id);
    let tab_snapshot = snapshot::tab_snapshot(&inner.app, tab, ffi_id);
    let note = snapshot::note(&inner.app, ffi_id, tab_id);
    let unreadable = inner.app.note_unreadable(tab_id).map(|error| ErrorInfo {
        code: error.code.clone(),
        message: error.message.clone(),
    });
    Ok(OpenFileResult {
        tab: Some(tab_snapshot),
        note,
        unreadable,
        opened_externally: false,
    })
}

fn open_result_now(inner: &mut Inner, relative_path: &str) -> Result<OpenFileResult, MobileError> {
    open_result(inner, relative_path, None)
}

fn note_details(item: app_core::Item) -> NoteDetails {
    NoteDetails {
        id: item.id,
        object_type: item.object_type,
        title: item.title,
        relative_path: item.relative_path,
        revision: item.revision,
        properties: item
            .properties
            .into_iter()
            .map(|(name, value)| PropertyEntry {
                name,
                value_json: value.to_string(),
            })
            .collect(),
        body: item.body,
    }
}

fn core_plugin_action(action: PluginAction) -> app_core::PluginAction {
    match action {
        PluginAction::SetEnabled { enabled } => app_core::PluginAction::SetEnabled(enabled),
        PluginAction::Uninstall => app_core::PluginAction::Uninstall,
        PluginAction::ApproveUpdate => app_core::PluginAction::ApproveUpdate,
        PluginAction::DeclineUpdate => app_core::PluginAction::DeclineUpdate,
        PluginAction::CheckForUpdate => app_core::PluginAction::CheckForUpdate,
        PluginAction::Restart => app_core::PluginAction::Restart,
    }
}

fn parse_id(text: &str) -> Result<CoreId, MobileError> {
    CoreId::from_hex(text.trim()).ok_or_else(|| MobileError::InvalidInput {
        message: "That identifier isn't valid.".to_owned(),
    })
}

fn core_account_action(
    action: AccountAction,
) -> Result<app_core::account::AccountAction, MobileError> {
    use app_core::account::AccountAction as Core;
    Ok(match action {
        AccountAction::SetServer { server } => Core::SetServer(server),
        AccountAction::SignIn => Core::SignIn,
        AccountAction::CancelSignIn => Core::CancelSignIn,
        AccountAction::Retry => Core::Retry,
        AccountAction::ConfirmCode => Core::ConfirmCode,
        AccountAction::Approve { index } => {
            Core::Approve(usize::try_from(index).unwrap_or(usize::MAX))
        }
        AccountAction::ConfirmApproval => Core::ConfirmApproval,
        AccountAction::CancelApproval => Core::CancelApproval,
        AccountAction::Remove { device } => Core::Remove(parse_id(&device)?),
        AccountAction::ToggleKeep { device } => Core::ToggleKeep(parse_id(&device)?),
        AccountAction::ConfirmRemove => Core::ConfirmRemove,
        AccountAction::CancelRemove => Core::CancelRemove,
        AccountAction::EndSessions { device } => Core::EndSessions(parse_id(&device)?),
        AccountAction::RenameDevice { name } => Core::RenameDevice(name),
        AccountAction::DismissKit => Core::DismissKit,
        AccountAction::ExportKit { path } => Core::ExportKit(PathBuf::from(path)),
        AccountAction::ConfirmExportKit => Core::ConfirmExportKit,
        AccountAction::CancelExportKit => Core::CancelExportKit,
        AccountAction::Recover { path, secret } => Core::Recover {
            path: PathBuf::from(path),
            secret,
        },
        AccountAction::ConfirmRecovery => Core::ConfirmRecovery,
        AccountAction::OpenInvitation { link } => Core::OpenInvitation(link),
        AccountAction::AcceptInvitation => Core::AcceptInvitation,
        AccountAction::ConfirmInvitationCode => Core::ConfirmInvitationCode,
        AccountAction::CancelInvitation => Core::CancelInvitation,
        AccountAction::Download { .. }
        | AccountAction::DownloadInvited { .. }
        | AccountAction::FolderNotEmpty => {
            return Err(MobileError::InvalidInput {
                message: "Use the download methods for that action.".to_owned(),
            });
        }
        AccountAction::CancelDownload => Core::CancelDownload,
        AccountAction::CheckChainAgain { account } => Core::CheckChainAgain(parse_id(&account)?),
        AccountAction::StartReset => Core::StartReset,
        AccountAction::ConfirmReset { code } => Core::ConfirmReset(code),
        AccountAction::ConfirmResetWait { index } => {
            Core::ConfirmResetWait(usize::try_from(index).unwrap_or(usize::MAX))
        }
        AccountAction::SetUpAfterReset { index } => {
            Core::SetUpAfterReset(usize::try_from(index).unwrap_or(usize::MAX))
        }
        AccountAction::AcceptReset { index } => {
            Core::AcceptReset(usize::try_from(index).unwrap_or(usize::MAX))
        }
        AccountAction::ConfirmAcceptReset => Core::ConfirmAcceptReset,
        AccountAction::CancelAcceptReset => Core::CancelAcceptReset,
        AccountAction::SignOut => Core::SignOut,
        AccountAction::ConfirmSignOut => Core::ConfirmSignOut,
        AccountAction::CancelSignOut => Core::CancelSignOut,
        AccountAction::Upgrade => Core::Upgrade,
        AccountAction::ManageBilling => Core::ManageBilling,
        AccountAction::DeleteAccount => Core::DeleteAccount,
        AccountAction::KeepSynced { workspace } => Core::KeepSynced(parse_id(&workspace)?),
    })
}

/// `action` for the core, or none for an answer to a question that `screen`
/// no longer asks in the same words. That one asks again.
fn core_sync_action(
    action: SyncAction,
    screen: &app_core::folder_sync::FolderSyncScreen,
) -> Result<Option<app_core::folder_sync::FolderSyncAction>, MobileError> {
    use app_core::folder_sync::{FolderSyncAction as Core, HeldChoice, OpKey};
    Ok(Some(match action {
        SyncAction::TurnOn => Core::TurnOn,
        SyncAction::DownloadHere { workspace } => Core::DownloadHere(parse_id(&workspace)?),
        SyncAction::TurnOff => Core::TurnOff,
        SyncAction::Pause => Core::Pause,
        SyncAction::Resume => Core::Resume,
        SyncAction::Choose {
            rid,
            device,
            counter,
        } => Core::Choose {
            rid: parse_id(&rid)?,
            key: OpKey {
                device: parse_id(&device)?,
                counter,
            },
        },
        SyncAction::KeepLastGood { rid } => Core::KeepLastGood(parse_id(&rid)?),
        SyncAction::KeepHeld { rid, choice, shown } => {
            let rid = parse_id(&rid)?;
            let mut rows = screen.held.iter().filter(|row| row.rid == rid);
            let Some(row) = rows.find(|row| row.shown.mark() == shown) else {
                return Ok(None);
            };
            Core::KeepHeld {
                rid,
                shown: row.shown.clone(),
                choice: match choice {
                    HeldChoiceKind::KeepLive => HeldChoice::KeepLive,
                    HeldChoiceKind::KeepMine => HeldChoice::KeepMine,
                    HeldChoiceKind::KeepBoth => HeldChoice::KeepBoth,
                },
            }
        }
        SyncAction::ConfirmFolder { folder } => Core::ConfirmFolder(folder),
        SyncAction::RestoreMarker { domain } => Core::RestoreMarker(parse_id(&domain)?),
        SyncAction::RestoreArchived { index } => {
            Core::RestoreArchived(usize::try_from(index).unwrap_or(usize::MAX))
        }
        SyncAction::DiscardArchived { index } => {
            Core::DiscardArchived(usize::try_from(index).unwrap_or(usize::MAX))
        }
        SyncAction::ConfirmDeletedAway { path } => Core::ConfirmDeletedAway(path),
        SyncAction::KeepDeletedAway { path } => Core::KeepDeletedAway(path),
        SyncAction::Connect => Core::Connect,
        SyncAction::DismissRestore => Core::DismissRestore,
        SyncAction::ResetDevices => Core::ResetDevices,
        SyncAction::SetUpAgain => Core::SetUpAgain,
        SyncAction::DeleteSyncedCopy => Core::DeleteSyncedCopy,
    }))
}

fn parse_member_role(text: &str) -> Result<app_core::members::Role, MobileError> {
    use app_core::members::Role;
    match text.trim().to_ascii_lowercase().as_str() {
        "owner" => Ok(Role::Owner),
        "admin" => Ok(Role::Admin),
        "editor" => Ok(Role::Editor),
        "viewer" => Ok(Role::Viewer),
        _ => Err(MobileError::InvalidInput {
            message: "That role isn't valid.".to_owned(),
        }),
    }
}

fn parse_member_level(text: &str) -> Result<app_core::members::Level, MobileError> {
    use app_core::members::Level;
    match text.trim().to_ascii_lowercase().as_str() {
        "read" => Ok(Level::Read),
        "write" => Ok(Level::Write),
        "manage" => Ok(Level::Manage),
        _ => Err(MobileError::InvalidInput {
            message: "That access level isn't valid.".to_owned(),
        }),
    }
}

fn parse_member_digest(text: &str) -> Result<app_core::members::Digest, MobileError> {
    app_core::members::Digest::from_hex(text.trim()).ok_or_else(|| MobileError::InvalidInput {
        message: "That request identifier isn't valid.".to_owned(),
    })
}

/// `action` for the core, or none for an answer to a question that `screen`
/// no longer asks in the same words. That one asks again.
fn core_members_action(
    action: MembersAction,
    screen: &app_core::members::MembersScreen,
) -> Result<Option<app_core::members::MembersAction>, MobileError> {
    use app_core::members::MembersAction as Core;
    Ok(Some(match action {
        MembersAction::Refresh => Core::Refresh,
        MembersAction::Invite { role, your_name } => Core::Invite {
            role: parse_member_role(&role)?,
            your_name,
        },
        MembersAction::CopyLink { invitation } => Core::CopyLink(parse_id(&invitation)?),
        MembersAction::Copied => Core::Copied,
        MembersAction::Revoke { invitation } => Core::Revoke(parse_id(&invitation)?),
        MembersAction::SetRole { account, role } => Core::SetRole {
            account: parse_id(&account)?,
            role: parse_member_role(&role)?,
        },
        MembersAction::Remove { account } => Core::Remove(parse_id(&account)?),
        MembersAction::TransferOwner { account } => Core::TransferOwner(parse_id(&account)?),
        MembersAction::Leave => Core::Leave,
        MembersAction::Approve { commit } => Core::Approve(parse_member_digest(&commit)?),
        MembersAction::ConfirmApproval => Core::ConfirmApproval,
        MembersAction::CancelApproval => Core::CancelApproval,
        MembersAction::Restrict { path } => Core::Restrict(path),
        MembersAction::Grant {
            domain,
            account,
            level,
        } => Core::Grant {
            domain: parse_id(&domain)?,
            account: parse_id(&account)?,
            level: parse_member_level(&level)?,
        },
        MembersAction::TakeOff { domain, account } => Core::TakeOff {
            domain: parse_id(&domain)?,
            account: parse_id(&account)?,
        },
        MembersAction::HandOff { domain, account } => Core::HandOff {
            domain: parse_id(&domain)?,
            account: parse_id(&account)?,
        },
        MembersAction::DeleteFolder { domain } => Core::DeleteFolder(parse_id(&domain)?),
        MembersAction::ConfirmMove { rid, shown } => {
            let rid = parse_id(&rid)?;
            let mut rows = screen.moves.iter().filter(|row| row.rid == rid);
            let Some(row) = rows.find(|row| row.shown.mark() == shown) else {
                return Ok(None);
            };
            Core::ConfirmMove {
                rid,
                shown: row.shown.clone(),
            }
        }
        MembersAction::ConfirmHeld { folder, shown } => {
            let mut rows = screen.held.iter().filter(|row| row.folder == folder);
            let Some(row) = rows.find(|row| row.mark() == shown) else {
                return Ok(None);
            };
            Core::ConfirmHeld {
                folder,
                people: row.people.clone(),
            }
        }
        MembersAction::DismissMovedIn => Core::DismissMovedIn,
    }))
}

fn core_plugin_place(
    place: PluginPlaceSnapshot,
    tabs: &HashMap<u64, app_core::TabId>,
) -> Result<app_core::PluginPlace, MobileError> {
    Ok(match place {
        PluginPlaceSnapshot::Page { page_id } => app_core::PluginPlace::Page(page_id),
        PluginPlaceSnapshot::Sidebar { page_id } => app_core::PluginPlace::Sidebar(page_id),
        PluginPlaceSnapshot::Settings { section_id } => app_core::PluginPlace::Settings(section_id),
        PluginPlaceSnapshot::Inbox {
            plugin_id,
            section_id,
        } => app_core::PluginPlace::Inbox {
            plugin: plugin_id,
            section: section_id,
        },
        PluginPlaceSnapshot::Panel { tab_id } => {
            let tab = tabs
                .get(&tab_id)
                .copied()
                .ok_or_else(|| MobileError::InvalidInput {
                    message: "That tab isn't open.".to_owned(),
                })?;
            app_core::PluginPlace::Panel(tab)
        }
    })
}

fn core_input_value(value: PluginInputValueSnapshot) -> plugin_host::Value {
    match value.kind.as_str() {
        "multiline" => plugin_host::Value::Multiline(value.text.unwrap_or_default()),
        "checkbox" => plugin_host::Value::Checkbox(value.flag.unwrap_or(false)),
        "choice" => plugin_host::Value::Choice(value.choice),
        "date" => plugin_host::Value::Date(value.date),
        "dateTime" => plugin_host::Value::DateTime(value.date),
        _ => plugin_host::Value::Text(value.text.unwrap_or_default()),
    }
}

fn core_plugin_event(event: PluginEventSnapshot) -> plugin_host::Event {
    use plugin_host::Event;
    match event {
        PluginEventSnapshot::Pressed { node } => Event::Pressed(node),
        PluginEventSnapshot::Selected { node, item } => {
            Event::Selected(plugin_host::Target { node, item })
        }
        PluginEventSnapshot::Activated { node, item } => {
            Event::Activated(plugin_host::Target { node, item })
        }
        PluginEventSnapshot::Sorted { node, column } => {
            Event::Sorted(plugin_host::ColumnPress { node, column })
        }
        PluginEventSnapshot::Changed { node, value } => Event::Changed(plugin_host::Field {
            node,
            value: core_input_value(value),
        }),
        PluginEventSnapshot::Submitted { node, fields } => {
            Event::Submitted(plugin_host::Submission {
                node,
                fields: fields
                    .into_iter()
                    .map(|field| plugin_host::Field {
                        node: field.node,
                        value: core_input_value(field.value),
                    })
                    .collect(),
            })
        }
        PluginEventSnapshot::Chosen { node } => Event::Chosen(node),
        PluginEventSnapshot::Checked {
            node,
            item,
            checked,
        } => Event::Checked(plugin_host::Check {
            node,
            item,
            checked,
        }),
        PluginEventSnapshot::Named { node, name } => {
            Event::Named(plugin_host::Naming { node, name })
        }
        PluginEventSnapshot::Cancelled { node } => Event::Cancelled(node),
    }
}

fn canonical_root(root: &Path) -> Result<PathBuf, MobileError> {
    std::fs::canonicalize(root).map_err(|error| MobileError::Core {
        code: "workspace_unavailable".to_owned(),
        message: format!("Noura couldn't find the workspace folder: {error}"),
    })
}

fn validated_relative(relative_path: &str) -> Result<PathBuf, MobileError> {
    if relative_path.is_empty() || relative_path.starts_with('/') || relative_path.contains('\\') {
        return Err(MobileError::InvalidInput {
            message: "Noura only uses workspace-relative paths.".to_owned(),
        });
    }
    let mut relative = PathBuf::new();
    for component in Path::new(relative_path).components() {
        match component {
            Component::Normal(part) => relative.push(part),
            _ => {
                return Err(MobileError::InvalidInput {
                    message: "Noura only uses workspace-relative paths.".to_owned(),
                });
            }
        }
    }
    if relative.as_os_str().is_empty() {
        return Err(MobileError::InvalidInput {
            message: "Noura only uses workspace-relative paths.".to_owned(),
        });
    }
    Ok(relative)
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::{ExecutorKind, ExecutorPresence};

    struct NoopBridge;

    impl PlatformBridge for NoopBridge {
        fn open_url(&self, _url: String) {}
        fn open_auth_url(&self, _url: String, _callback_scheme: String) {}
        fn copy_text(&self, _text: String) {}
        fn open_file(&self, _path: String) {}
        fn share_file(&self, _path: String) {}
    }

    fn held_row(copy: bool) -> app_core::folder_sync::HeldEntry {
        app_core::folder_sync::HeldEntry {
            rid: CoreId([1; 16]),
            path: "Pay.md".to_owned(),
            copy,
            shown: Default::default(),
        }
    }

    /// A file that may hold text from a restricted folder says so, and its
    /// buttons say what they do to it, in each language.
    #[test]
    fn a_held_copy_asks_what_the_desktop_asks() {
        use app_core::folder_sync::FolderSyncScreen;
        use app_core::i18n::Lang;

        for (lang, words) in [
            (
                Lang::En,
                [
                    "people outside that folder can read it",
                    "Move to Trash",
                    "Sync anyway",
                ],
            ),
            (
                Lang::Fr,
                [
                    "pourront le lire",
                    "Mettre à la corbeille",
                    "Synchroniser quand même",
                ],
            ),
            (
                Lang::Es,
                [
                    "podrán leerlo",
                    "Mover a la papelera",
                    "Sincronizar de todos modos",
                ],
            ),
        ] {
            let mut screen = FolderSyncScreen {
                held: vec![held_row(true)],
                ..FolderSyncScreen::default()
            };
            let row = snapshot::sync_screen(&screen, lang, String::new(), None)
                .held
                .remove(0);
            assert!(row.line.contains(words[0]), "{}", row.line);
            assert!(row.copy);
            let choices: Vec<_> = row
                .choices
                .iter()
                .map(|c| (c.label.as_str(), c.choice))
                .collect();
            assert_eq!(
                choices,
                [
                    (words[1], HeldChoiceKind::KeepLive),
                    (words[2], HeldChoiceKind::KeepMine)
                ]
            );
            // A version that only differs has nothing to share or trash.
            screen.held = vec![held_row(false)];
            let row = snapshot::sync_screen(&screen, lang, String::new(), None)
                .held
                .remove(0);
            assert!(!row.copy);
            assert_eq!(row.choices.len(), 3);
            assert!(!row.line.contains(words[0]));
        }
    }

    /// An answer counts for the question on the screen and no other: one
    /// about other people or another folder asks again.
    #[test]
    fn a_yes_covers_only_what_the_row_said() {
        use app_core::folder_sync::{FolderSyncAction, FolderSyncScreen};
        use app_core::i18n::Lang;
        use app_core::members::{HeldEntry, MembersAction as Core, MembersScreen};

        let screen = FolderSyncScreen {
            held: vec![held_row(true)],
            ..FolderSyncScreen::default()
        };
        let row = snapshot::sync_screen(&screen, Lang::En, String::new(), None)
            .held
            .remove(0);
        let keep = |shown: &str| SyncAction::KeepHeld {
            rid: row.rid.clone(),
            choice: HeldChoiceKind::KeepMine,
            shown: shown.to_owned(),
        };
        assert_eq!(
            core_sync_action(keep(&row.shown), &screen).unwrap(),
            Some(FolderSyncAction::KeepHeld {
                rid: CoreId([1; 16]),
                choice: app_core::folder_sync::HeldChoice::KeepMine,
                shown: Default::default(),
            })
        );
        assert_eq!(core_sync_action(keep("other"), &screen).unwrap(), None);
        let gone = FolderSyncScreen::default();
        assert_eq!(core_sync_action(keep(&row.shown), &gone).unwrap(), None);

        let waiting = |people: &[u8]| MembersScreen {
            held: vec![HeldEntry {
                folder: "Pay".to_owned(),
                label: String::new(),
                people: people.iter().map(|id| CoreId([*id; 16])).collect(),
            }],
            ..MembersScreen::default()
        };
        let one = waiting(&[2]);
        let row = snapshot::members_screen(&one, Lang::En).held.remove(0);
        let confirm = || MembersAction::ConfirmHeld {
            folder: row.folder.clone(),
            shown: row.shown.clone(),
        };
        assert_eq!(
            core_members_action(confirm(), &one).unwrap(),
            Some(Core::ConfirmHeld {
                folder: "Pay".to_owned(),
                people: one.held[0].people.clone(),
            })
        );
        assert_eq!(
            core_members_action(confirm(), &waiting(&[2, 3])).unwrap(),
            None,
            "someone joined since"
        );
    }

    /// The phone shows the waiting files and the moved-in warning in the
    /// language chosen in Noura.
    #[test]
    fn members_lines_speak_the_language_of_the_phone() {
        use app_core::i18n::Lang;
        use app_core::members::{HeldEntry, MembersScreen};

        let screen = MembersScreen {
            held: vec![HeldEntry {
                folder: "Pay".to_owned(),
                label: "1 file in Pay waits for you. Confirming shows it to 1 more person."
                    .to_owned(),
                people: Default::default(),
            }],
            moved_in: Some(
                "You moved Pay.md into a restricted folder. Anyone who reads its old folder keeps its earlier versions."
                    .to_owned(),
            ),
            ..MembersScreen::default()
        };
        let fr = snapshot::members_screen(&screen, Lang::Fr);
        assert_eq!(
            fr.held[0].label,
            "1 fichier dans Pay vous attend. Confirmer le montre à 1 personne de plus."
        );
        assert_eq!(
            fr.moved_in.as_deref(),
            Some(
                "Vous avez déplacé Pay.md dans un dossier restreint. Toute personne qui lit son ancien dossier garde ses versions antérieures."
            )
        );
        let es = snapshot::members_screen(&screen, Lang::Es);
        assert_eq!(
            es.held[0].label,
            "1 archivo en Pay te espera. Al confirmar, se muestra a 1 persona más."
        );
        assert_eq!(
            es.moved_in.as_deref(),
            Some(
                "Moviste Pay.md a una carpeta restringida. Quien lea su carpeta anterior conserva sus versiones anteriores."
            )
        );
    }

    fn launch_temp() -> (tempfile::TempDir, Arc<MobileApp>) {
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path().join("docs/Workspace");
        std::fs::create_dir_all(&ws).unwrap();
        let mobile = launch_in(dir.path());
        mobile
            .open_workspace(ws.to_str().unwrap().to_owned())
            .unwrap();
        (dir, mobile)
    }

    /// The app with its data under `dir`, as another start finds it.
    fn launch_in(dir: &Path) -> Arc<MobileApp> {
        MobileApp::launch(
            MobileConfig {
                app_data_path: dir.join("app-data").to_str().unwrap().to_owned(),
                documents_path: dir.join("docs").to_str().unwrap().to_owned(),
                platform: PlatformKind::Ios,
                locale: Some("en-US".to_owned()),
                time_zone: Some("America/Toronto".to_owned()),
                tablet: false,
                device_name: None,
            },
            Arc::new(NoopBridge),
        )
        .unwrap()
    }

    #[test]
    fn a_chosen_folder_opens_as_it_is() {
        let (dir, mobile) = launch_temp();
        let at = |path: &str| dir.path().join(path);
        let open = |path: &str| mobile.open_chosen_folder(at(path).to_str().unwrap().to_owned());
        let id = |snapshot: AppSnapshot| snapshot.workspace.unwrap().id;

        // Files of yours stay byte for byte.
        std::fs::create_dir_all(at("Elsewhere/Recipes")).unwrap();
        let bytes: &[u8] = b"no title\r\n\r\n  odd   spacing  \r\n";
        std::fs::write(at("Elsewhere/Recipes/soup.md"), bytes).unwrap();
        let recipes = id(open("Elsewhere/Recipes").unwrap());
        assert_eq!(
            std::fs::read(at("Elsewhere/Recipes/soup.md")).unwrap(),
            bytes
        );

        // A workspace opens again as itself.
        let first = id(open("docs/Workspace").unwrap());
        assert_ne!(first, recipes);
        assert_eq!(id(open("Elsewhere/Recipes").unwrap()), recipes);

        std::fs::create_dir_all(at("docs/Workspace/Notes")).unwrap();
        for nested in ["docs", "docs/Workspace/Notes", "Elsewhere"] {
            let refused = open(nested).unwrap_err();
            assert_eq!(refused.to_string(), "A workspace can't hold another one.");
            assert!(!at(nested).join(".noura").exists(), "{nested}");
        }

        // Moved while Noura didn't know, then chosen again.
        std::fs::rename(at("Elsewhere/Recipes"), at("Elsewhere/Food")).unwrap();
        assert_eq!(id(open("Elsewhere/Food").unwrap()), recipes);
        let paths: Vec<String> = mobile
            .snapshot()
            .recents
            .into_iter()
            .map(|r| r.path)
            .collect();
        assert!(
            !paths.iter().any(|path| path.ends_with("Recipes")),
            "{paths:?}"
        );
    }

    #[test]
    fn remote_orbs_client_only_presence_queue_and_stop() {
        let (dir, mobile) = launch_temp();
        assert_eq!(
            mobile.lock().app.executor_role(),
            app_core::ExecutorRole::ClientOnly
        );

        // Online desktop and runner appear in orbs_home places.
        mobile.lock().app.set_executor_presence(vec![
            ExecutorPresence {
                device_id: "mac-mini".to_owned(),
                label: "Office Mac".to_owned(),
                kind: ExecutorKind::Desktop,
                sandboxed: true,
                active_runs: 0,
            },
            ExecutorPresence {
                device_id: "vps-1".to_owned(),
                label: "Cloud Runner".to_owned(),
                kind: ExecutorKind::Runner,
                sandboxed: true,
                active_runs: 1,
            },
        ]);
        let home = mobile.orbs_home().unwrap();
        let place_names: Vec<&str> = home
            .places
            .iter()
            .map(|place| place.name.as_str())
            .collect();
        assert!(place_names.contains(&"Office Mac"));
        assert!(place_names.contains(&"Cloud Runner"));

        // Creating an Orb works offline, and sending without sync fails cleanly.
        let orb = mobile.create_orb("Helper".to_owned()).unwrap();
        assert!(
            mobile
                .send_to_orb(orb.id.clone(), "Check inbox".to_owned())
                .is_err()
        );
        assert!(
            !mobile
                .orbs_list()
                .unwrap()
                .iter()
                .any(|item| item.id == "orb_00000000000000000000000000")
        );

        // A queued run record projects status "queued", can_stop = true, and stop_ai_run cancels it.
        let run_id = local_core::new_object_id("orb-run");
        let chat_id = local_core::new_object_id("chat");
        let run_dir = dir
            .path()
            .join("docs/Workspace/Orbs/Helper/Runs/2026-12-20");
        std::fs::create_dir_all(&run_dir).unwrap();
        std::fs::write(
            run_dir.join(format!("{run_id}.md")),
            format!(
                "---\nid: {run_id}\ntype: orb-run\ncreated: 2026-12-20T14:00:00Z\nupdated: 2026-12-20T14:00:00Z\norb_id: {}\nchat_id: {chat_id}\ntitle: Queued check\nstarted_by: you\nstatus: queued\n---\n",
                orb.id
            ),
        )
        .unwrap();
        mobile.lock().app.rescan();

        let home = mobile.orbs_home().unwrap();
        let queued = home
            .running
            .iter()
            .find(|row| row.id == run_id)
            .expect("queued run should appear in home.running");
        assert_eq!(queued.status, "queued");
        assert_eq!(queued.status_label, "Queued for your computer");

        let queued_orb = mobile
            .orbs_list()
            .unwrap()
            .into_iter()
            .find(|item| item.id == orb.id)
            .expect("custom orb should be listed");
        assert_eq!(queued_orb.active_run_status.as_deref(), Some("queued"));
        assert_eq!(
            queued_orb.last_message_preview.as_deref(),
            Some("Queued check")
        );
        assert!(queued_orb.last_activity_at.is_some());

        let view = mobile.read_run_view(run_id.to_owned()).unwrap();
        assert_eq!(view.row.status, "queued");
        assert!(view.can_stop);

        mobile.stop_ai_run(run_id.to_owned()).unwrap();
        let stopped = mobile.read_run_view(run_id.to_owned()).unwrap();
        assert_eq!(stopped.row.status, "cancelled");
        assert!(!stopped.can_stop);
    }

    #[test]
    fn tool_approval_decision_enum_excludes_always() {
        let (_dir, mobile) = launch_temp();
        // Answering a non-existent prompt succeeds cleanly as a no-op for Once, Run, and Deny.
        for decision in [
            ToolApprovalDecision::Once,
            ToolApprovalDecision::Run,
            ToolApprovalDecision::Deny,
        ] {
            mobile
                .answer_tool_approval(
                    "run_missing".to_owned(),
                    "call_missing".to_owned(),
                    decision,
                )
                .unwrap();
        }
    }

    #[test]
    fn unified_search_and_recents_cover_all_types_and_respect_filters() {
        let (dir, mobile) = launch_temp();
        let ws = dir.path().join("docs/Workspace");

        // Enable shipped mobile plugins so all object types appear.
        let plugins_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/ios/Noura/Resources/KernelPlugins");
        mobile.set_shipped_plugins(plugins_dir.to_string_lossy().into_owned());
        for plugin in ["tasks", "calendar", "projects", "chat", "orbs"] {
            let _ = mobile.act_on_plugin(
                plugin.to_owned(),
                PluginAction::SetEnabled { enabled: true },
            );
        }

        // Seed a note, task, event, project, chat, and orb on disk.
        let note_path = ws.join("Quarterly Plan.md");
        std::fs::write(&note_path, "# Quarterly Plan\nAtlas launch checklist.\n").unwrap();

        let task_id = local_core::new_object_id("task");
        let task_dir = ws.join("Tasks");
        std::fs::create_dir_all(&task_dir).unwrap();
        std::fs::write(
            task_dir.join("Ship Atlas.md"),
            format!(
                "---\nid: {task_id}\ntype: task\ncreated: 2026-12-20T08:00:00Z\nupdated: 2026-12-20T12:00:00Z\ntitle: Ship Atlas\ndue: 2026-12-24\nstatus: open\n---\n"
            ),
        )
        .unwrap();

        let event_id = local_core::new_object_id("event");
        let event_dir = ws.join("Calendar");
        std::fs::create_dir_all(&event_dir).unwrap();
        std::fs::write(
            event_dir.join("Atlas Review.md"),
            format!(
                "---\nid: {event_id}\ntype: event\ncreated: 2026-12-20T09:00:00Z\nupdated: 2026-12-20T11:00:00Z\ntitle: Atlas Review\nstart: 2026-12-22T14:00:00Z\nend: 2026-12-22T15:00:00Z\n---\n"
            ),
        )
        .unwrap();

        let project_id = local_core::new_object_id("project");
        let project_dir = ws.join("Projects");
        std::fs::create_dir_all(&project_dir).unwrap();
        std::fs::write(
            project_dir.join("Atlas.md"),
            format!(
                "---\nid: {project_id}\ntype: project\ncreated: 2026-12-19T10:00:00Z\nupdated: 2026-12-20T10:00:00Z\ntitle: Atlas\nstatus: active\n---\n"
            ),
        )
        .unwrap();

        // Another folder's engine writes the chat, since the app's could find
        // a write in its own folder half done and finish it first.
        let elsewhere = tempfile::tempdir().unwrap();
        let engine = local_core::WorkspaceEngine::create_with_app_data(
            elsewhere.path().join("Garden"),
            elsewhere.path().join("data"),
        )
        .unwrap();
        let created_chat = engine
            .create_chat(local_core::CreateChatInput {
                title: "Launch Discussion".to_owned(),
                retention: None,
                retention_days: None,
            })
            .unwrap()
            .value;
        engine
            .append_chat_user_message(local_core::AppendChatUserMessageInput {
                chat_id: created_chat.id.clone(),
                expected_chat_revision: created_chat.revision.clone(),
                content: "Any update on Atlas?".to_owned(),
                run_id: "run_test".to_owned(),
                epoch: None,
            })
            .unwrap();
        let chat_folder = engine.chat_folder(&created_chat.id).unwrap();
        drop(engine);
        std::fs::create_dir_all(ws.join(&chat_folder).parent().unwrap()).unwrap();
        std::fs::rename(
            elsewhere.path().join("Garden").join(&chat_folder),
            ws.join(&chat_folder),
        )
        .unwrap();
        let orb = mobile.create_orb("Atlas Helper".to_owned()).unwrap();
        mobile.lock().app.rescan();

        let recents = mobile.search_recents(Some(50), None).unwrap();
        let kinds: HashSet<&str> = recents.iter().map(|item| item.kind.as_str()).collect();
        assert!(
            kinds.contains("note"),
            "recents should include note: {recents:?}"
        );
        assert!(
            kinds.contains("task"),
            "recents should include task: {recents:?}"
        );
        assert!(
            kinds.contains("event"),
            "recents should include event: {recents:?}"
        );
        assert!(
            kinds.contains("project"),
            "recents should include project: {recents:?}"
        );
        assert!(
            kinds.contains("chat"),
            "recents should include chat: {recents:?}"
        );
        assert!(
            kinds.contains("orb"),
            "recents should include orb: {recents:?}"
        );

        let task_item = recents
            .iter()
            .find(|item| item.object_id.as_deref() == Some(&task_id))
            .unwrap();
        assert_eq!(task_item.detail, "Due Dec 24");
        let event_item = recents
            .iter()
            .find(|item| item.object_id.as_deref() == Some(&event_id))
            .unwrap();
        assert_eq!(event_item.detail, "Dec 22, 14:00");
        let project_item = recents
            .iter()
            .find(|item| item.object_id.as_deref() == Some(&project_id))
            .unwrap();
        assert_eq!(project_item.detail, "Active");

        // Unified search matches across note body, task, event, project, chat message, and orb.
        let hits = mobile
            .search_unified("Atlas".to_owned(), None, Some(50))
            .unwrap();
        let hit_kinds: HashSet<&str> = hits.iter().map(|item| item.kind.as_str()).collect();
        for expected in ["note", "task", "event", "project", "chat", "orb"] {
            assert!(
                hit_kinds.contains(expected),
                "missing {expected} in {hits:?}"
            );
        }

        // Kind filter restricts results cleanly.
        let only_events = mobile
            .search_unified("Atlas".to_owned(), Some("event".to_owned()), Some(20))
            .unwrap();
        assert_eq!(only_events.len(), 1);
        assert_eq!(only_events[0].object_id.as_deref(), Some(event_id.as_str()));

        // Disabling tasks removes task items from recents and search.
        let _ = mobile.act_on_plugin(
            "tasks".to_owned(),
            PluginAction::SetEnabled { enabled: false },
        );
        let recents_no_tasks = mobile.search_recents(Some(50), None).unwrap();
        assert!(!recents_no_tasks.iter().any(|item| item.kind == "task"));
        assert!(
            !recents_no_tasks
                .iter()
                .any(|item| item.id == format!("orb:{DEFAULT_ORB_ID}"))
        );
        assert!(
            recents_no_tasks
                .iter()
                .any(|item| item.object_id.as_deref() == Some(&orb.id))
        );
    }

    #[test]
    fn orb_template_and_proposals_round_trip() {
        let (dir, mobile) = launch_temp();
        let orb = mobile
            .create_orb_with_template("Morning Brief".to_owned(), OrbTemplateKind::DailyBriefing)
            .unwrap();
        assert_eq!(orb.title, "Morning Brief");
        assert_eq!(orb.color.as_deref(), Some("orange"));
        assert!(!orb.triggers.is_empty());
        let heartbeat = dir
            .path()
            .join("docs/Workspace/Orbs/Morning Brief/HEARTBEAT.md");
        assert!(heartbeat.exists(), "DailyBriefing must seed HEARTBEAT.md");

        assert!(mobile.proposals().is_empty());
        assert!(mobile.discard_proposal("missing".to_owned()).is_err());
        assert!(mobile.approve_proposal("missing".to_owned()).is_err());
    }

    #[test]
    fn language_switch_localizes_mobile_ffi_and_plugins() {
        let (dir, mobile) = launch_temp();
        let ws = dir.path().join("docs/Workspace");
        let plugins_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/ios/Noura/Resources/KernelPlugins");
        mobile.set_shipped_plugins(plugins_dir.to_string_lossy().into_owned());
        let _ = mobile.act_on_plugin(
            "tasks".to_owned(),
            PluginAction::SetEnabled { enabled: true },
        );
        let task_id = local_core::new_object_id("task");
        let task_dir = ws.join("Tasks");
        std::fs::create_dir_all(&task_dir).unwrap();
        std::fs::write(
            task_dir.join("Plan trip.md"),
            format!(
                "---\nid: {task_id}\ntype: task\ncreated: 2026-12-20T08:00:00Z\nupdated: 2026-12-20T12:00:00Z\ntitle: Plan trip\ndue: 2026-12-24\nstatus: open\n---\n"
            ),
        )
        .unwrap();
        mobile.lock().app.rescan();

        assert_eq!(mobile.set_language(LanguageChoice::Fr), "fr");
        assert_eq!(mobile.language_choice(), LanguageChoice::Fr);
        assert_eq!(mobile.effective_locale(), "fr");
        let fr_task = mobile
            .search_recents(Some(20), Some("task".to_owned()))
            .unwrap()
            .into_iter()
            .find(|item| item.object_id.as_deref() == Some(&task_id))
            .unwrap();
        assert_eq!(fr_task.detail, "Éch. 24 déc.");

        assert_eq!(mobile.set_language(LanguageChoice::Es), "es");
        assert_eq!(mobile.language_choice(), LanguageChoice::Es);
        let es_task = mobile
            .search_recents(Some(20), Some("task".to_owned()))
            .unwrap()
            .into_iter()
            .find(|item| item.object_id.as_deref() == Some(&task_id))
            .unwrap();
        assert_eq!(es_task.detail, "Vence 24 dic");

        // The Tasks plugin installs and draws in the background.
        let mut saw_es_title = false;
        for _ in 0..600 {
            if mobile
                .plugin_pages()
                .iter()
                .any(|page| page.plugin_id == "tasks" && page.title == "Tareas")
            {
                saw_es_title = true;
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(saw_es_title, "tasks plugin page should localize to Tareas");
    }

    /// Text you typed over an older one never replaces what another app
    /// wrote meanwhile, and comes back in the notice.
    #[test]
    fn older_typed_text_never_replaces_a_newer_one() {
        let (dir, mobile) = launch_temp();
        let plugins_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/ios/Noura/Resources/KernelPlugins");
        mobile.set_shipped_plugins(plugins_dir.to_string_lossy().into_owned());
        let on = PluginAction::SetEnabled { enabled: true };
        let _ = mobile.act_on_plugin("tasks".to_owned(), on);
        let task_id = local_core::new_object_id("task");
        let folder = dir.path().join("docs/Workspace/Tasks");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("Plan trip.md");
        let task = |text: &str| {
            format!(
                "---\nid: {task_id}\ntype: task\ncreated: 2026-12-20T08:00:00Z\nupdated: 2026-12-20T12:00:00Z\nstatus: todo\n---\n{text}\n"
            )
        };
        std::fs::write(&path, task("Pack.")).unwrap();
        mobile.lock().app.rescan();

        fn find<'a>(
            node: &'a PluginNodeSnapshot,
            is: &dyn Fn(&PluginNodeSnapshot) -> bool,
        ) -> Option<&'a PluginNodeSnapshot> {
            if is(node) {
                return Some(node);
            }
            node.children.iter().find_map(|child| find(child, is))
        }
        let wait = |what: &str, done: &mut dyn FnMut() -> bool| {
            for _ in 0..600 {
                if done() {
                    return;
                }
                thread::sleep(Duration::from_millis(50));
            }
            panic!("{what} never happened");
        };
        let mut page = None;
        wait("the Tasks page", &mut || {
            page = mobile
                .plugin_pages()
                .into_iter()
                .find(|page| page.plugin_id == "tasks");
            page.is_some()
        });
        let page = page.unwrap().page_id;
        let place = || PluginPlaceSnapshot::Page {
            page_id: page.clone(),
        };
        let send = |event, over: Option<&str>| {
            mobile
                .send_plugin_event(place(), event, over.map(str::to_owned))
                .unwrap();
        };
        let shown = || {
            let root = mobile.plugin_page_view(page.clone())?.root?;
            let node = find(&root, &|node| node.id.starts_with("selected-description"))?;
            match &node.kind {
                PluginNodeKindSnapshot::Editable { value, .. } => {
                    Some((node.id.clone(), value.clone()))
                }
                _ => None,
            }
        };
        let sidebar = PluginPlaceSnapshot::Sidebar {
            page_id: page.clone(),
        };
        let all = PluginEventSnapshot::Selected {
            node: "views".to_owned(),
            item: "view:all".to_owned(),
        };
        mobile.send_plugin_event(sidebar, all, None).unwrap();
        wait("the task's details", &mut || {
            if shown().is_some() {
                return true;
            }
            let row = mobile.plugin_page_view(page.clone()).and_then(|view| {
                let root = view.root?;
                let is_row = |node: &PluginNodeSnapshot| {
                    matches!(&node.kind, PluginNodeKindSnapshot::Item { label, .. } if label == "Plan trip")
                };
                let list = find(&root, &|node| node.children.iter().any(is_row))?;
                let row = list.children.iter().find(|node| is_row(node))?;
                Some((list.id.clone(), row.id.clone()))
            });
            if let Some((node, item)) = row {
                send(PluginEventSnapshot::Selected { node, item }, None);
            }
            false
        });
        let (field, _) = shown().unwrap();
        let type_text = |text: &str, over| {
            let event = PluginEventSnapshot::Changed {
                node: field.clone(),
                value: PluginInputValueSnapshot {
                    kind: "multiline".to_owned(),
                    text: Some(text.to_owned()),
                    flag: None,
                    choice: None,
                    date: None,
                },
            };
            send(event, over);
        };
        let file = || std::fs::read_to_string(&path).unwrap();
        let workspace = mobile.snapshot().workspace.unwrap().id;
        let kept = || {
            let folder = dir.path().join("app-data/workspaces").join(&workspace);
            std::fs::read_to_string(folder.join("unsaved-text.json")).unwrap_or_default()
        };

        // Another app's text is on the screen by the time yours goes.
        std::fs::write(&path, task("Pack the tent.")).unwrap();
        mobile.lock().app.rescan();
        wait("the newer text", &mut || {
            shown().is_some_and(|(_, value)| value == "Pack the tent.")
        });
        type_text("Older words", Some("Pack."));
        let mut notice = None;
        wait("the notice", &mut || {
            notice = mobile.snapshot().notice;
            notice.is_some()
        });
        let notice = notice.unwrap();
        assert_eq!(notice.title, "Your text wasn't saved");
        assert_eq!(notice.message, "It changed elsewhere.");
        let copy = notice.copy.expect("your text back");
        assert_eq!((&*copy.label, &*copy.text), ("Copy text", "Older words"));
        assert!(file().ends_with("---\nPack the tent.\n"), "{}", file());

        // It waits on this device as soon as the app leaves the front, until
        // it's saved after all.
        mobile.flush().unwrap();
        assert!(kept().contains("Older words"), "{}", kept());
        type_text("Older words", Some("Pack the tent."));
        wait("your text", &mut || file().ends_with("---\nOlder words\n"));
        wait("no notice", &mut || mobile.snapshot().notice.is_none());
        assert!(!kept().contains("Older words"), "{}", kept());

        // The system ends the app with the notice still there.
        std::fs::write(&path, task("Pack the stove.")).unwrap();
        mobile.lock().app.rescan();
        wait("the newest text", &mut || {
            shown().is_some_and(|(_, value)| value == "Pack the stove.")
        });
        type_text("Lost words", Some("Older words"));
        wait("the notice again", &mut || {
            mobile.snapshot().notice.is_some()
        });
        type_text("More lost words", Some("Oldest words"));
        wait("the newer notice", &mut || {
            mobile.flush().unwrap();
            kept().contains("More lost words")
        });
        drop(mobile);

        // The next start offers both, one after the other, and the one after
        // that neither.
        let offered = |mobile: &MobileApp| {
            mobile.wait_for_ready(None).unwrap();
            let copy = mobile.snapshot().notice.and_then(|notice| notice.copy);
            copy.map(|copy| copy.text)
        };
        let mobile = launch_in(dir.path());
        assert_eq!(offered(&mobile).as_deref(), Some("Lost words"));
        // The phone takes the notice to show it, then waits for your answer.
        // Copying the text keeps it here, so the next start offers it again.
        mobile.keep_notice_text();
        mobile.dismiss_notice();
        assert!(mobile.snapshot().notice.is_none());
        drop(mobile);
        let mobile = launch_in(dir.path());
        assert_eq!(offered(&mobile).as_deref(), Some("Lost words"));
        // Discarding it forgets it, and the next one shows.
        mobile.keep_notice_text();
        mobile.dismiss_notice();
        mobile.forget_unsaved("Lost words".to_owned());
        assert_eq!(offered(&mobile).as_deref(), Some("More lost words"));
        mobile.keep_notice_text();
        mobile.dismiss_notice();
        mobile.forget_unsaved("More lost words".to_owned());
        assert!(mobile.snapshot().notice.is_none());
        drop(mobile);
        assert_eq!(offered(&launch_in(dir.path())), None);
    }
}

//! What every window of the app shares: the open workspace, with its one
//! index and watcher, the newest listing of its files, their problems and
//! the notes changed last, the rail order, this device's preferences, the
//! plugins service, each window's view state, which it saves together, the
//! writes still on their way to disk, the update service, and a quit or
//! workspace switch that waits for every window's notes to save.
//!
//! Each [`App`](crate::App) is one window. A window that changes what
//! the others show publishes it here and wakes them; each one applies it
//! on its next [`App::poll`](crate::App::poll). The watch thread publishes
//! the changes it finds here too, and tells every window who made them.

use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, Weak},
};

use local_core::{ChangeCounts, WorkspaceEngine};

use crate::{
    AppError, FileTree, LanguageChoice, PendingWrites, PluginTool, Preferences, Problem, System,
    Updates, Workspace, WorkspaceService,
    ai::{Ai, ToolBox},
    app::{Change, Listeners, plugins::Typing},
    i18n::Lang,
    links::LinkFiles,
    plugins::{PluginService, Plugins, SystemClock, SystemLocale},
    preferences::PreferencesStore,
    problems,
    remote_images::RemoteImages,
    speech_kernel::SpeechKernel,
    view_state::{StoredView, StoredWindow, ViewStore},
    watch::{Rescans, Snapshot, Update, Watch},
};

/// The languages you likely speak, for the speech model to recommend
/// until you say: the one Noura shows, then the computer's first one,
/// since someone may keep Noura in English and dictate in French.
fn spoken_languages(
    system: Arc<dyn System>,
    choice: Arc<std::sync::RwLock<LanguageChoice>>,
) -> Arc<dyn Fn() -> Vec<String> + Send + Sync> {
    Arc::new(move || {
        let choice = *choice.read().unwrap_or_else(|error| error.into_inner());
        let locale = system.locale();
        let shown = Lang::from_tag(&crate::i18n::effective_locale(choice, locale.as_deref()));
        let mut languages = vec![shown.code().to_owned()];
        let computers = locale
            .as_deref()
            .and_then(|tag| tag.trim().split(['-', '_', '.']).next())
            .map(str::to_ascii_lowercase)
            .filter(|code| !code.is_empty() && *code != languages[0]);
        languages.extend(computers);
        languages
    })
}

/// How many moves the session remembers for windows that haven't caught
/// up yet. A window further behind lets its tabs follow their files by
/// stable ID alone.
const MOVES_KEPT: usize = 256;

/// The tools of the session's running plugins, for AI runs. It holds the
/// session weakly, so the AI service it lives in doesn't keep the session.
/// It reads them from the plugins' frame, so an AI run never waits for the
/// plugins service's lock to list them.
struct SessionTools(Weak<Session>);

impl ToolBox for SessionTools {
    fn tools(&self) -> Vec<PluginTool> {
        self.0
            .upgrade()
            .map(|session| session.plugins.frame().tools().to_vec())
            .unwrap_or_default()
    }

    fn plugin_name(&self, id: &str) -> Option<String> {
        let frame = self.0.upgrade()?.plugins.frame();
        frame.plugin_name(id).map(str::to_owned)
    }

    fn call(
        &self,
        plugin: &str,
        name: &str,
        arguments: &str,
        key: Option<&str>,
    ) -> Result<String, AppError> {
        self.0
            .upgrade()
            .ok_or_else(|| AppError::new("app_closed", "Noura closed before the tool ran."))?
            .plugins
            .call_tool(plugin, name, arguments, key)
    }
}

/// What a session starts with besides its app data, system and rescans.
struct Services {
    writes: PendingWrites,
    updates: Updates,
    plugins: PluginService,
    speech: Arc<SpeechKernel>,
    ai: Arc<Ai>,
    caldav: Arc<crate::caldav::CalDavService>,
    profile_keys: Arc<local_core::ProfileKeys>,
    language: Arc<std::sync::RwLock<LanguageChoice>>,
}

/// A window's identity for this session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct WindowKey(u64);

impl WindowKey {
    /// Whichever window you used last, for what a kernel event opens.
    pub(crate) const LAST_USED: Self = Self(u64::MAX);
}

#[cfg(test)]
impl WindowKey {
    /// The key of the `index`th window a session opened.
    pub(crate) fn nth(index: u64) -> Self {
        Self(index)
    }
}

pub(crate) struct Session {
    pub(crate) app_data: PathBuf,
    pub(crate) service: Arc<WorkspaceService>,
    pub(crate) system: Arc<dyn System>,
    /// Writes that must reach disk before Noura restarts or quits.
    pub(crate) writes: PendingWrites,
    pub(crate) updates: Updates,
    /// How often the watch thread walks the whole workspace.
    rescans: Rescans,
    /// The files of the open workspace's newest listing, which the links
    /// in its notes resolve against.
    pub(crate) link_files: LinkFiles,
    /// The remote images notes asked for, which every window shares.
    pub(crate) remote_images: Arc<RemoteImages>,
    /// Asynchronous thumbnail previews for the Files home gallery.
    pub(crate) gallery_previews: Arc<crate::gallery_previews::GalleryPreviews>,
    state: Mutex<State>,
    /// Locked apart from `state`, so a plugin call never blocks a window
    /// that only reads the session. It takes its lock for one operation
    /// at a time, and never while `state`'s is held.
    plugins: PluginService,
    /// What you type in the plugins' fields of each window. Any window can
    /// send it, as before it turns a plugin off.
    typing: Mutex<Vec<(WindowKey, Typing)>>,
    /// Speech, shortcuts, paste and the menu bar, which the plugins that
    /// hold them reach and Settings shows.
    pub(crate) speech: Arc<SpeechKernel>,
    /// Two-way CalDAV sync background service.
    caldav: Arc<crate::caldav::CalDavService>,
    /// The sync account every window's account screens show.
    account: Mutex<Arc<dyn crate::account::AccountBackend>>,
    /// The open workspace's sync, which Settings shows.
    folder_sync: Mutex<Arc<dyn crate::folder_sync::FolderSyncBackend>>,
    /// The share dialog's backend.
    shares: Mutex<Arc<dyn crate::shares::ShareBackend>>,
    /// The Members section's backend.
    members: Mutex<Arc<dyn crate::members::MembersBackend>>,
    /// The AI providers, consents and runs every window shares.
    pub(crate) ai: Arc<Ai>,
    /// This device's profile and its credential service names.
    profile_keys: Arc<local_core::ProfileKeys>,
    /// The display language chosen on this device, shared with plugin locale reads.
    language: Arc<std::sync::RwLock<LanguageChoice>>,
}

struct State {
    workspace: Option<Arc<Workspace>>,
    /// Counts the workspaces opened so far. A window that shows an
    /// earlier one has closed.
    opening: u64,
    /// The newest listing of the open workspace's files, with every
    /// folder closed.
    tree: Option<FileTree>,
    /// The open workspace's problems in that listing.
    problems: Vec<Problem>,
    /// The notes changed last in that listing, newest first.
    recent: Vec<crate::inbox::RecentEntry>,
    /// The workspace files changed last in that listing, newest first.
    gallery: Vec<crate::inbox::RecentEntry>,
    /// The engine's change counts when that listing was made. An older
    /// listing never replaces it.
    counts: ChangeCounts,
    /// Keeps the open workspace in step with its folder.
    watch: Option<Watch>,
    /// Counts the listings so far.
    listing: u64,
    /// Items that moved, each with the listing that first showed it.
    moves: VecDeque<(u64, String, String)>,
    /// Items that moved, with the engine's change counts right after the
    /// move, until a listing that counts it shows it.
    pending_moves: Vec<(ChangeCounts, String, String)>,
    /// The rail order and per-workspace UI choices the open workspace's
    /// windows share.
    rail_order: Vec<String>,
    hidden_rail_pages: Vec<String>,
    hidden_new_actions: Vec<String>,
    new_note_location: crate::view_state::NewNoteLocation,
    /// Counts the changes to the rail order or per-workspace UI choices.
    rail: u64,
    /// Counts the changes to the recent list.
    recents: u64,
    /// This device's preferences as a window changed them last, and how
    /// many changes there were.
    preferences: Option<Preferences>,
    preferences_version: u64,
    /// The windows on the open workspace, in the order they opened.
    windows: Vec<Window>,
    views: ViewStore,
    next_key: u64,
    /// The quit or workspace switch waiting for the windows' notes.
    departure: Option<Departure>,
    /// Counts the departures so far.
    departures: u64,
}

/// A quit, or a switch to another workspace, which closes every window,
/// or a restart to update: it waits until each open window that shows
/// notes has them on disk.
struct Departure {
    round: u64,
    /// The window that asked, which quits or opens the workspace once
    /// every window is ready.
    by: WindowKey,
    /// The windows whose notes are on disk.
    ready: Vec<WindowKey>,
}

struct Window {
    key: WindowKey,
    /// How to wake the window. `None` once its `App` is gone without
    /// closing, as when Noura quits: its view state stays saved.
    listeners: Option<Listeners>,
    view: StoredWindow,
    /// Whether the window shows notes or holds what you type in a plugin's
    /// field, which a departure waits for.
    has_text: bool,
}

/// Rail order and per-workspace UI customization shared across windows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WorkspaceUiState {
    pub(crate) rail_order: Vec<String>,
    pub(crate) hidden_rail_pages: Vec<String>,
    pub(crate) hidden_new_actions: Vec<String>,
    pub(crate) new_note_location: crate::view_state::NewNoteLocation,
}

/// What a window needs once it opened a workspace.
pub(crate) struct Adopted {
    pub(crate) opening: u64,
    pub(crate) listing: u64,
    pub(crate) rail: u64,
    pub(crate) recents: u64,
    /// The workspace's saved windows and rail order.
    pub(crate) view: StoredView,
}

/// A listing newer than the one a window shows.
pub(crate) struct Listing {
    pub(crate) version: u64,
    pub(crate) tree: FileTree,
    pub(crate) problems: Vec<Problem>,
    pub(crate) recent: Vec<crate::inbox::RecentEntry>,
    pub(crate) gallery: Vec<crate::inbox::RecentEntry>,
    /// The engine's change counts when the listing was made.
    pub(crate) counts: ChangeCounts,
    /// What moved since the window's listing, in order.
    pub(crate) moves: Vec<(String, String)>,
}

/// The state a new window starts from.
pub(crate) struct Current {
    pub(crate) listing: u64,
    pub(crate) tree: Option<FileTree>,
    pub(crate) problems: Vec<Problem>,
    pub(crate) recent: Vec<crate::inbox::RecentEntry>,
    pub(crate) gallery: Vec<crate::inbox::RecentEntry>,
    pub(crate) rail: u64,
    pub(crate) recents: u64,
}

impl Session {
    pub(crate) fn new(app_data: &Path, system: Arc<dyn System>, rescans: Rescans) -> Arc<Self> {
        Arc::new_cyclic(|session: &Weak<Self>| {
            let writes = PendingWrites::default();
            // The update service wakes every open window when its status
            // changes.
            let woken = session.clone();
            let clock = system.clone();
            let updates = Updates::new(
                writes.clone(),
                Arc::new(move |change| {
                    if let Some(session) = woken.upgrade() {
                        session.emit_all(change);
                    }
                }),
                Arc::new(move || clock.now()),
            );
            // The next version's plugins download with it.
            let updating = session.clone();
            updates.set_prepare(Arc::new(move |version| {
                let plugins = updating.upgrade().map(|session| session.plugins().clone());
                if let Some(plugins) = plugins {
                    plugins.download_for_update(version);
                }
            }));
            let mut plugins = Plugins::new(app_data);
            // A plugin's reload watcher wakes every window once it read a
            // new build.
            let reloaded = session.clone();
            plugins.set_wake(Arc::new(move || {
                if let Some(session) = reloaded.upgrade() {
                    session.wake_all();
                }
            }));
            let language = Arc::new(std::sync::RwLock::new(
                PreferencesStore::new(app_data).load().language,
            ));
            // Plugins read the time, time zone, and display locale from the
            // system and preferences, which tests fix.
            plugins.set_clock(Arc::new(SystemClock(system.clone())));
            plugins.set_locale(Arc::new(SystemLocale {
                system: system.clone(),
                language: language.clone(),
            }));
            let vault = system.credential_vault();
            let opened = match system.credential_migration_lock_dir() {
                Some(dir) => {
                    local_core::ProfileKeys::open_with_lock_dir(app_data, vault.clone(), dir)
                }
                None => local_core::ProfileKeys::open(app_data, vault.clone()),
            };
            let profile_keys = match opened {
                Ok(keys) => keys,
                Err(error) => {
                    tracing::warn!(code = %error.code, "the app data folder's profile couldn't be opened");
                    local_core::ProfileKeys::unavailable(app_data, vault, error)
                }
            };
            // Run the one-time credential migration off the UI thread so a
            // keychain prompt at launch never leaves the window blank before
            // its first frame renders. Every credential access also calls
            // `ensure_migrated()` under `ProfileKeys`'s lock, so readers still
            // wait for migration when they actually need a secret.
            if !profile_keys.profile().migrated() {
                let migrating = profile_keys.clone();
                let _ = std::thread::Builder::new()
                    .name("noura-credential-migration".into())
                    .spawn(move || {
                        if let Err(error) = migrating.ensure_migrated() {
                            tracing::warn!(
                                code = %error.code,
                                "the credential migration didn't finish at startup"
                            );
                        }
                    });
            }
            // AI runs wake every window as their answers arrive, keep
            // provider keys in the system's credential store, expire chats
            // by its clock, and run the tools of the session's plugins.
            let ai = Ai::new_with_keys(
                app_data,
                system.clone(),
                profile_keys.clone(),
                language.clone(),
            );
            let devices = system.speech_devices();
            // The first run you start asks for permission to notify you.
            ai.set_notifier(devices.notifier.clone());
            let woken = session.clone();
            ai.set_wake(Arc::new(move || {
                if let Some(session) = woken.upgrade() {
                    session.wake_all();
                }
            }));
            ai.set_toolbox(Arc::new(SessionTools(session.clone())));
            // Run records name this device while the open workspace syncs.
            let syncing = session.clone();
            ai.set_executor(Arc::new(move || {
                syncing.upgrade().and_then(|session| session.this_device())
            }));
            // An Orb's runs take their leases where the open workspace
            // syncs (sync-v2.md §34).
            let leasing = session.clone();
            ai.set_lease_sites(Arc::new(move || {
                leasing
                    .upgrade()
                    .and_then(|session| session.folder_sync().lease_site())
            }));
            let pausing = session.clone();
            ai.set_sync_paused(Arc::new(move || {
                pausing.upgrade().is_some_and(|session| {
                    session.folder_sync().screen().phase
                        == crate::folder_sync::FolderSyncPhase::Paused
                })
            }));
            let blobs = session.clone();
            ai.set_run_blob_sites(Arc::new(move || {
                blobs
                    .upgrade()
                    .and_then(|session| session.folder_sync().run_blob_site())
            }));
            plugins.set_ai(ai.clone());
            // Speech records, transcribes and pastes with the system's
            // devices, and wakes every window as text arrives.
            let speech = SpeechKernel::new(
                app_data,
                devices,
                spoken_languages(system.clone(), language.clone()),
            );
            let woken = session.clone();
            speech.set_wake(Arc::new(move || {
                if let Some(session) = woken.upgrade() {
                    session.wake_all();
                }
            }));
            plugins.set_speech(speech.clone());
            let plugin_service = PluginService::new(plugins);
            ai.set_plugins(plugin_service.downgrade());
            let caldav = Arc::new(crate::caldav::CalDavService::new(
                app_data,
                profile_keys.clone(),
                system.clone(),
                language.clone(),
            ));
            let woken = session.clone();
            caldav.set_wake(Arc::new(move || {
                if let Some(session) = woken.upgrade() {
                    session.wake_all();
                }
            }));
            let services = Services {
                writes,
                updates,
                plugins: plugin_service,
                speech,
                ai,
                caldav,
                profile_keys,
                language,
            };
            let gallery_previews = Arc::new(crate::gallery_previews::GalleryPreviews::new());
            let woken = session.clone();
            gallery_previews.set_wake(Arc::new(move || {
                if let Some(session) = woken.upgrade() {
                    session.wake_all();
                }
            }));
            Self::with(app_data, system, rescans, services, gallery_previews)
        })
    }

    fn with(
        app_data: &Path,
        system: Arc<dyn System>,
        rescans: Rescans,
        services: Services,
        gallery_previews: Arc<crate::gallery_previews::GalleryPreviews>,
    ) -> Self {
        let Services {
            writes,
            updates,
            plugins,
            speech,
            ai,
            caldav,
            profile_keys,
            language,
        } = services;
        Self {
            app_data: app_data.to_owned(),
            service: Arc::new(WorkspaceService::with_system(app_data, system.clone())),
            system,
            writes,
            updates,
            rescans,
            link_files: LinkFiles::default(),
            remote_images: Arc::default(),
            gallery_previews,
            typing: Mutex::default(),
            state: Mutex::new(State {
                workspace: None,
                opening: 0,
                tree: None,
                problems: Vec::new(),
                recent: Vec::new(),
                gallery: Vec::new(),
                counts: ChangeCounts::default(),
                watch: None,
                listing: 0,
                moves: VecDeque::new(),
                pending_moves: Vec::new(),
                rail_order: Vec::new(),
                hidden_rail_pages: Vec::new(),
                hidden_new_actions: Vec::new(),
                new_note_location: crate::view_state::NewNoteLocation::default(),
                rail: 0,
                recents: 0,
                preferences: None,
                preferences_version: 0,
                windows: Vec::new(),
                views: ViewStore::new(app_data),
                next_key: 0,
                departure: None,
                departures: 0,
            }),
            plugins,
            speech,
            caldav,
            account: Mutex::new(Arc::new(crate::account::NoAccount::default())),
            folder_sync: Mutex::new(Arc::new(crate::folder_sync::NoFolderSync::default())),
            shares: Mutex::new(Arc::new(crate::shares::NoShares::default())),
            members: Mutex::new(Arc::new(crate::members::NoMembers::default())),
            ai,
            profile_keys,
            language,
        }
    }

    /// This device's ID in your sync account, while the open workspace
    /// syncs, as run records name their executor.
    fn this_device(&self) -> Option<String> {
        use crate::folder_sync::FolderSyncPhase;
        let phase = self.folder_sync().screen().phase;
        if !matches!(
            phase,
            FolderSyncPhase::On | FolderSyncPhase::Paused | FolderSyncPhase::Unreachable
        ) {
            return None;
        }
        let from_account = match self.account().screen().phase {
            crate::account::AccountPhase::SignedIn(view) => view
                .devices
                .iter()
                .find(|device| device.this_device)
                .map(|device| device.device.to_hex()),
            _ => None,
        };
        from_account.or_else(|| {
            self.folder_sync()
                .lease_site()
                .map(|site| site.device().to_hex())
        })
    }

    /// The sync account backend every window shares.
    pub(crate) fn profile_keys(&self) -> Arc<local_core::ProfileKeys> {
        self.profile_keys.clone()
    }

    pub(crate) fn account(&self) -> Arc<dyn crate::account::AccountBackend> {
        self.account
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    /// Runs the account screens with `backend`, which wakes every window
    /// when the screens change.
    pub(crate) fn set_account(self: &Arc<Self>, backend: Arc<dyn crate::account::AccountBackend>) {
        let session = Arc::downgrade(self);
        backend.set_wake(Arc::new(move || {
            if let Some(session) = session.upgrade() {
                session.emit_all(Change::Account);
            }
        }));
        *self
            .account
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = backend;
    }

    /// The open workspace's sync, which every window's Settings shows.
    pub(crate) fn folder_sync(&self) -> Arc<dyn crate::folder_sync::FolderSyncBackend> {
        self.folder_sync
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    /// Runs the open workspace's sync with `backend`, which wakes every
    /// window when its state changes, and tells it which workspace is open.
    pub(crate) fn set_folder_sync(
        self: &Arc<Self>,
        backend: Arc<dyn crate::folder_sync::FolderSyncBackend>,
    ) {
        let session = Arc::downgrade(self);
        backend.set_wake(Arc::new(move || {
            if let Some(session) = session.upgrade() {
                session.emit_all(Change::Account);
            }
        }));
        let open = self.lock().workspace.as_ref().map(|w| w.shared_engine());
        backend.attach(open);
        *self
            .folder_sync
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = backend;
    }

    /// The share dialog's backend.
    pub(crate) fn shares(&self) -> Arc<dyn crate::shares::ShareBackend> {
        self.shares
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    /// Runs the share dialog with `backend`, which wakes every window when
    /// the dialog changes.
    pub(crate) fn set_shares(self: &Arc<Self>, backend: Arc<dyn crate::shares::ShareBackend>) {
        let session = Arc::downgrade(self);
        backend.set_wake(Arc::new(move || {
            if let Some(session) = session.upgrade() {
                session.emit_all(Change::Account);
            }
        }));
        *self
            .shares
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = backend;
    }

    /// The Members section's backend.
    pub(crate) fn members(&self) -> Arc<dyn crate::members::MembersBackend> {
        self.members
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    /// Runs the Members section with `backend`, which wakes every window
    /// when the section changes.
    pub(crate) fn set_members(self: &Arc<Self>, backend: Arc<dyn crate::members::MembersBackend>) {
        let session = Arc::downgrade(self);
        backend.set_wake(Arc::new(move || {
            if let Some(session) = session.upgrade() {
                session.emit_all(Change::Account);
            }
        }));
        *self
            .members
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = backend;
    }

    /// The plugins service every window shares. Each of its calls takes
    /// its lock and lets it go before it returns.
    pub(crate) fn plugins(&self) -> &PluginService {
        &self.plugins
    }

    /// The session's CalDAV background sync service.
    pub(crate) fn caldav(&self) -> &crate::caldav::CalDavService {
        &self.caldav
    }

    /// Wake every open window to apply a change, such as a plugin's new
    /// build.
    pub(crate) fn wake_all(&self) {
        self.emit_all(Change::WorkFinished);
    }

    /// Tell every open window about `change`.
    fn emit_all(&self, change: Change) {
        let windows: Vec<Listeners> = self
            .lock()
            .windows
            .iter()
            .filter_map(|window| window.listeners.clone())
            .collect();
        for listeners in windows {
            listeners.emit(change);
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// Add a window, woken through `listeners`.
    pub(crate) fn join(&self, listeners: Listeners) -> WindowKey {
        let mut state = self.lock();
        let key = WindowKey(state.next_key);
        state.next_key += 1;
        state.windows.push(Window {
            key,
            listeners: Some(listeners),
            view: StoredWindow::default(),
            has_text: false,
        });
        key
    }

    /// The window's `App` is gone without closing, as when Noura quits.
    /// Its view state stays saved, and it no longer counts as open.
    pub(crate) fn leave(&self, key: WindowKey) {
        let mut state = self.lock();
        if let Some(window) = state.window(key) {
            window.listeners = None;
        }
        state.flush_after_last();
        let waiting = state.window_gone(key);
        drop(state);
        wake(waiting);
    }

    /// Stop the session's background workers that hold the workspace engine
    /// or upgrade the session and wait for them, so the workspace's index
    /// closes before the last window finishes dropping.
    pub(crate) fn finish_background(&self) {
        let watch = self.lock().watch.take();
        if let Some(watch) = watch {
            watch.finish();
        }
        self.gallery_previews.finish();
        self.caldav.finish_background();
        self.ai.finish_background();
    }

    /// Whether a window still shows this session.
    pub(crate) fn any_window_open(&self) -> bool {
        self.lock()
            .windows
            .iter()
            .any(|window| window.listeners.is_some())
    }

    /// Whether a window other than `key` still shows this session.
    pub(crate) fn others_open(&self, key: WindowKey) -> bool {
        self.lock()
            .windows
            .iter()
            .any(|window| window.key != key && window.listeners.is_some())
    }

    /// Close the window. Its view state leaves the saved windows while
    /// another window stays open. The last window's stays, so it comes
    /// back at the next launch as when Noura quits.
    pub(crate) fn close(&self, key: WindowKey) {
        self.lock_typing().retain(|(window, _)| *window != key);
        let mut state = self.lock();
        let others = state
            .windows
            .iter()
            .any(|window| window.key != key && window.listeners.is_some());
        if others {
            state.windows.retain(|window| window.key != key);
            state.write();
        } else if let Some(window) = state.window(key) {
            window.listeners = None;
        }
        state.flush_after_last();
        let waiting = state.window_gone(key);
        drop(state);
        wake(waiting);
    }

    pub(crate) fn opening(&self) -> u64 {
        self.lock().opening
    }

    /// The window `key` opened `workspace`, listed as `snapshot` when the
    /// engine's change counts were `counts`, and shown as `tree`. Every
    /// other window closes, the previous workspace's watch thread stops,
    /// and a new one watches `workspace`. Returns the workspace's saved
    /// view state for the window to restore.
    pub(crate) fn adopt(
        self: &Arc<Self>,
        key: WindowKey,
        workspace: Arc<Workspace>,
        tree: &FileTree,
        snapshot: &Snapshot,
        counts: ChangeCounts,
    ) -> Adopted {
        let index = LinkFiles::index(tree, snapshot);
        let mut state = self.lock();
        // The previous workspace's watch thread publishes nothing once the
        // opening changes, and stops below, once the lock is free for it.
        let previous = state.watch.take();
        state.opening += 1;
        state.listing += 1;
        state.tree = Some(tree.clone());
        self.link_files.list(index);
        self.gallery_previews.clear();
        state.problems.clone_from(&snapshot.problems);
        state.recent.clone_from(&snapshot.recent);
        state.gallery.clone_from(&snapshot.gallery);
        state.counts = counts;
        state.moves.clear();
        state.pending_moves.clear();
        state.watch = self.watch(&workspace, snapshot, counts, state.opening);
        let view = state.views.load(workspace.id());
        let engine = workspace.shared_engine();
        state.workspace = Some(workspace);
        state.rail_order.clone_from(&view.rail_order);
        state.hidden_rail_pages.clone_from(&view.hidden_rail_pages);
        state
            .hidden_new_actions
            .clone_from(&view.hidden_new_actions);
        state.new_note_location = view.new_note_location.clone();
        state.rail += 1;
        state.recents += 1;
        let closing: Vec<Listeners> = state
            .windows
            .iter()
            .filter(|window| window.key != key)
            .filter_map(|window| window.listeners.clone())
            .collect();
        state.windows.retain(|window| window.key == key);
        state.departure = None;
        let adopted = Adopted {
            opening: state.opening,
            listing: state.listing,
            rail: state.rail,
            recents: state.recents,
            view,
        };
        drop(state);
        if let Some(previous) = previous {
            previous.finish();
        }
        self.folder_sync().attach(Some(engine.clone()));
        self.caldav.attach(Some(engine));
        for listeners in closing {
            listeners.emit(Change::Screen);
        }
        adopted
    }

    /// The state a window opening now on the open workspace starts from.
    pub(crate) fn current(&self) -> Current {
        let state = self.lock();
        Current {
            listing: state.listing,
            tree: state.tree.clone(),
            problems: state.problems.clone(),
            recent: state.recent.clone(),
            gallery: state.gallery.clone(),
            rail: state.rail,
            recents: state.recents,
        }
    }

    /// `listed`, the problems a listing of `engine`'s workspace found,
    /// with the objects whose properties don't fit the schema of the
    /// running plugin that holds their type.
    pub(crate) fn problems_with_schemas(
        &self,
        engine: &WorkspaceEngine,
        listed: &[Problem],
    ) -> Vec<Problem> {
        // The plugins stay locked only while their types are copied, so
        // the index read never holds up a window.
        let (types, names) = self.plugins.type_owners();
        problems::with_schema(listed, problems::schema(engine, &types, &names))
    }

    /// A window listed the files again as `snapshot`, shown as `tree`,
    /// when the engine's change counts were `counts`. `problems` are the
    /// listing's, with the schema problems of
    /// [`Self::problems_with_schemas`]. Every window except `key` wakes to
    /// show it, or every window when `key` is `None`, as for a listing made
    /// on another thread. The watch thread compares its next listings with
    /// it. Returns the listing version. When the watch thread published a
    /// newer listing meanwhile, the session keeps that one, and the window
    /// wakes to show it too.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn publish_listing(
        &self,
        key: Option<WindowKey>,
        opening: u64,
        tree: &FileTree,
        snapshot: &Snapshot,
        problems: &[Problem],
        counts: ChangeCounts,
    ) -> u64 {
        // The index is built before the lock, which every window's poll
        // takes.
        let index = LinkFiles::index(tree, snapshot);
        let mut state = self.lock();
        if opening != state.opening {
            return state.listing;
        }
        state.listing += 1;
        let newest = !counts.is_before(state.counts);
        if newest {
            state.tree = Some(tree.clone());
            self.link_files.list(index);
            state.problems = problems.to_vec();
            state.recent.clone_from(&snapshot.recent);
            state.gallery.clone_from(&snapshot.gallery);
            state.counts = counts;
            state.show_moves();
        }
        if let Some(watch) = &state.watch {
            watch.show(snapshot, counts);
        }
        let listing = state.listing;
        let woken = match key {
            Some(key) if newest => state.others(key),
            _ => state.all_listeners(),
        };
        drop(state);
        wake(woken);
        if newest || key.is_none() {
            listing
        } else {
            listing - 1
        }
    }

    /// The item at `from` moved to `to`, and the engine's change counts
    /// were `counts` right after. The windows hear of it with the first
    /// listing that shows it.
    pub(crate) fn record_move(&self, opening: u64, from: &str, to: &str, counts: ChangeCounts) {
        let mut state = self.lock();
        if opening != state.opening {
            return;
        }
        state
            .pending_moves
            .push((counts, from.to_owned(), to.to_owned()));
        // A listing may already show it, while the move waited for the
        // lock.
        if !state.counts.is_before(counts) {
            state.listing += 1;
            state.show_moves();
            let woken = state.all_listeners();
            drop(state);
            wake(woken);
        }
    }

    /// Start the thread that keeps `workspace` in step with its folder,
    /// for the workspace opening `opening`. It holds the session weakly,
    /// so the session closes once its last window goes.
    fn watch(
        self: &Arc<Self>,
        workspace: &Workspace,
        snapshot: &Snapshot,
        counts: ChangeCounts,
        opening: u64,
    ) -> Option<Watch> {
        let session: Weak<Self> = Arc::downgrade(self);
        let engine = workspace.shared_engine();
        Watch::start(
            workspace.shared_engine(),
            workspace.root().to_owned(),
            snapshot.clone(),
            counts,
            self.rescans,
            Box::new(move |update| {
                session
                    .upgrade()
                    .is_some_and(|session| session.publish_watch(opening, update, &engine))
            }),
        )
    }

    /// Look in the background for files other apps changed without the
    /// watcher reporting it.
    pub(crate) fn check_outside_changes(&self) {
        if let Some(watch) = &self.lock().watch {
            watch.check_soon();
        }
    }

    /// The watch thread listed the files of the workspace opening
    /// `opening` again after a change. Every window wakes and hears who
    /// made the change; the listing replaces the session's unless that is
    /// newer, with the schema problems of `engine`'s objects beside its
    /// own. Returns false once that workspace has closed.
    fn publish_watch(&self, opening: u64, update: Update, engine: &WorkspaceEngine) -> bool {
        let problems = self.problems_with_schemas(engine, &update.snapshot.problems);
        let index = LinkFiles::index(&update.tree, &update.snapshot);
        let mut state = self.lock();
        if opening != state.opening {
            return false;
        }
        if !update.counts.is_before(state.counts) {
            state.listing += 1;
            self.link_files.list(index);
            self.gallery_previews.clear();
            state.tree = Some(update.tree);
            state.problems = problems;
            state.recent = update.snapshot.recent;
            state.gallery = update.snapshot.gallery;
            state.counts = update.counts;
            state.show_moves();
        }
        let windows: Vec<Listeners> = state
            .windows
            .iter()
            .filter_map(|window| window.listeners.clone())
            .collect();
        drop(state);
        for listeners in windows {
            for origin in &update.origins {
                listeners.emit(Change::Files(*origin));
            }
        }
        true
    }

    /// The version of the newest listing.
    pub(crate) fn listing_version(&self) -> u64 {
        self.lock().listing
    }

    /// Wake every open window, as when work on another thread ended.
    pub(crate) fn wake_windows(&self) {
        let woken = self.lock().all_listeners();
        wake(woken);
    }

    /// The newest listing, when it is newer than `seen`.
    pub(crate) fn listing_since(&self, seen: u64) -> Option<Listing> {
        let state = self.lock();
        if state.listing <= seen {
            return None;
        }
        Some(Listing {
            version: state.listing,
            tree: state.tree.clone()?,
            problems: state.problems.clone(),
            recent: state.recent.clone(),
            gallery: state.gallery.clone(),
            counts: state.counts,
            moves: state
                .moves
                .iter()
                .filter(|(listing, ..)| *listing > seen)
                .map(|(_, from, to)| (from.clone(), to.clone()))
                .collect(),
        })
    }

    /// The window `key` changed the rail order or per-workspace UI choices.
    /// Returns the version.
    pub(crate) fn set_workspace_ui(
        &self,
        key: WindowKey,
        opening: u64,
        ui: WorkspaceUiState,
    ) -> u64 {
        let mut state = self.lock();
        if opening != state.opening {
            return state.rail;
        }
        state.rail_order = ui.rail_order;
        state.hidden_rail_pages = ui.hidden_rail_pages;
        state.hidden_new_actions = ui.hidden_new_actions;
        state.new_note_location = ui.new_note_location;
        state.rail += 1;
        let rail = state.rail;
        let others = state.others(key);
        drop(state);
        wake(others);
        rail
    }

    /// The rail order and per-workspace UI choices and their version, when
    /// newer than `seen`.
    pub(crate) fn rail_since(&self, seen: u64) -> Option<(u64, WorkspaceUiState)> {
        let state = self.lock();
        (state.rail > seen).then(|| {
            (
                state.rail,
                WorkspaceUiState {
                    rail_order: state.rail_order.clone(),
                    hidden_rail_pages: state.hidden_rail_pages.clone(),
                    hidden_new_actions: state.hidden_new_actions.clone(),
                    new_note_location: state.new_note_location.clone(),
                },
            )
        })
    }

    /// The window `key` changed the recent list. Returns the list's
    /// version.
    pub(crate) fn recents_changed(&self, key: WindowKey) -> u64 {
        let mut state = self.lock();
        state.recents += 1;
        let recents = state.recents;
        let others = state.others(key);
        drop(state);
        wake(others);
        recents
    }

    /// The recent list's version, when it is newer than `seen`.
    pub(crate) fn recents_since(&self, seen: u64) -> Option<u64> {
        let state = self.lock();
        (state.recents > seen).then_some(state.recents)
    }

    /// The window `key` changed this device's preferences, which every
    /// window draws with. Returns their version.
    pub(crate) fn set_preferences(&self, key: WindowKey, preferences: Preferences) -> u64 {
        let language_changed = {
            let mut language = self
                .language
                .write()
                .unwrap_or_else(|error| error.into_inner());
            let changed = *language != preferences.language;
            *language = preferences.language;
            changed
        };
        let mut state = self.lock();
        state.preferences = Some(preferences);
        state.preferences_version += 1;
        let version = state.preferences_version;
        let others = state.others(key);
        drop(state);
        if language_changed {
            // Until you set a speech language, Noura's picks the models it
            // recommends.
            self.speech.changed();
            self.plugins.locale_changed();
        }
        wake(others);
        version
    }

    /// The preferences and their version, when a window changed them
    /// since `seen`.
    pub(crate) fn preferences_since(&self, seen: u64) -> Option<(u64, Preferences)> {
        let state = self.lock();
        let preferences = state.preferences?;
        (state.preferences_version > seen).then_some((state.preferences_version, preferences))
    }

    /// The window `key` asks to quit or to open another workspace, which
    /// closes every window, or to restart to update. The other windows
    /// wake to save their notes.
    /// Returns the departure's round, or `None` while another departure
    /// waits.
    pub(crate) fn begin_departure(&self, key: WindowKey) -> Option<u64> {
        let mut state = self.lock();
        if state.departure.is_some() {
            return None;
        }
        state.departures += 1;
        let round = state.departures;
        state.departure = Some(Departure {
            round,
            by: key,
            ready: Vec::new(),
        });
        let others = state.others(key);
        drop(state);
        wake(others);
        Some(round)
    }

    /// Do `with` to what the window `key` holds of the text you type in
    /// plugins' fields.
    pub(crate) fn typing<R>(&self, key: WindowKey, with: impl FnOnce(&mut Typing) -> R) -> R {
        let mut windows = self.lock_typing();
        let at = windows.iter().position(|(window, _)| *window == key);
        let at = at.unwrap_or_else(|| {
            windows.push((key, Typing::default()));
            windows.len() - 1
        });
        with(&mut windows[at].1)
    }

    /// The windows that hold text you type in plugins' fields, or did.
    pub(crate) fn typing_windows(&self) -> Vec<WindowKey> {
        self.lock_typing()
            .iter()
            .map(|(window, _)| *window)
            .collect()
    }

    fn lock_typing(&self) -> std::sync::MutexGuard<'_, Vec<(WindowKey, Typing)>> {
        self.typing
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    /// Say whether the window `key` shows notes or holds what you type in a
    /// plugin's field. A departure waits only for the windows that do, since
    /// only they can hold edits that aren't on disk.
    pub(crate) fn set_has_text(&self, key: WindowKey, has_text: bool) {
        let mut state = self.lock();
        let Some(window) = state.window(key) else {
            return;
        };
        if window.has_text == has_text {
            return;
        }
        window.has_text = has_text;
        let asker = state
            .departure
            .as_ref()
            .map(|departure| departure.by)
            .filter(|by| *by != key && state.all_ready())
            .and_then(|by| state.listeners(by));
        drop(state);
        wake(asker.into_iter().collect());
    }

    /// The departure waiting now, and the window that asked for it.
    pub(crate) fn departure(&self) -> Option<(u64, WindowKey)> {
        self.lock()
            .departure
            .as_ref()
            .map(|departure| (departure.round, departure.by))
    }

    /// Say whether the window `key` has its notes on disk for the
    /// departure `round`. Returns whether every open window does; the
    /// window that asked wakes then.
    pub(crate) fn set_ready(&self, key: WindowKey, round: u64, ready: bool) -> bool {
        let mut state = self.lock();
        let Some(departure) = state
            .departure
            .as_mut()
            .filter(|departure| departure.round == round)
        else {
            return false;
        };
        departure.ready.retain(|window| *window != key);
        if ready {
            departure.ready.push(key);
        }
        let by = departure.by;
        let all = state.all_ready();
        let asker = (all && by != key).then(|| state.listeners(by)).flatten();
        drop(state);
        wake(asker.into_iter().collect());
        all
    }

    /// Whether every open window has its notes on disk for the departure
    /// `round`.
    pub(crate) fn all_ready(&self, round: u64) -> bool {
        let state = self.lock();
        state
            .departure
            .as_ref()
            .is_some_and(|departure| departure.round == round)
            && state.all_ready()
    }

    /// The departure `round` is over: it went ahead, or a window kept
    /// editing. The other windows wake to stop waiting.
    pub(crate) fn end_departure(&self, key: WindowKey, round: u64) {
        let mut state = self.lock();
        if state
            .departure
            .as_ref()
            .is_none_or(|departure| departure.round != round)
        {
            return;
        }
        state.departure = None;
        let others = state.others(key);
        drop(state);
        wake(others);
    }

    /// Keep the window's view state with the others, and save them all
    /// in the background when `write` says so.
    pub(crate) fn save_window(
        &self,
        key: WindowKey,
        opening: u64,
        view: StoredWindow,
        write: bool,
    ) {
        let mut state = self.lock();
        if opening != state.opening {
            return;
        }
        let Some(window) = state.window(key) else {
            return;
        };
        window.view = view;
        if write {
            state.write();
        }
    }
}

impl State {
    fn window(&mut self, key: WindowKey) -> Option<&mut Window> {
        self.windows.iter_mut().find(|window| window.key == key)
    }

    /// Whether every open window that shows notes is ready for the
    /// departure.
    fn all_ready(&self) -> bool {
        let Some(departure) = &self.departure else {
            return false;
        };
        self.windows
            .iter()
            .filter(|window| window.listeners.is_some() && window.has_text)
            .all(|window| departure.ready.contains(&window.key))
    }

    /// The window `key` closed or went away. A departure it asked for
    /// ends, and the windows that saved for it wake to stop waiting; once
    /// the others are ready for another window's departure, that window
    /// wakes to go ahead. Returns who to wake.
    fn window_gone(&mut self, key: WindowKey) -> Vec<Listeners> {
        let Some(departure) = &mut self.departure else {
            return Vec::new();
        };
        departure.ready.retain(|window| *window != key);
        if departure.by == key {
            self.departure = None;
            return self.others(key);
        }
        let by = departure.by;
        if self.all_ready() {
            return self.listeners(by).into_iter().collect();
        }
        Vec::new()
    }

    /// Save the open workspace's windows and rail order.
    fn write(&mut self) {
        let Some(workspace) = &self.workspace else {
            return;
        };
        let view = StoredView {
            windows: self
                .windows
                .iter()
                .map(|window| window.view.clone())
                .collect(),
            rail_order: self.rail_order.clone(),
            hidden_rail_pages: self.hidden_rail_pages.clone(),
            hidden_new_actions: self.hidden_new_actions.clone(),
            new_note_location: self.new_note_location.clone(),
        };
        let id = workspace.id().to_owned();
        self.views.save(&id, view);
    }

    /// Once no window is open, wait until the view state is on disk. A
    /// background thread can keep the session a moment longer, and a
    /// launch right after must find what the last window showed.
    fn flush_after_last(&mut self) {
        if self.windows.iter().all(|window| window.listeners.is_none()) {
            self.views.flush();
        }
    }

    /// How to wake the window `key`, while it is open.
    fn listeners(&self, key: WindowKey) -> Option<Listeners> {
        self.windows
            .iter()
            .find(|window| window.key == key)
            .and_then(|window| window.listeners.clone())
    }

    /// The moves the newest listing shows, which windows apply with it,
    /// tagged with that listing.
    fn show_moves(&mut self) {
        let (listing, counts) = (self.listing, self.counts);
        let pending = std::mem::take(&mut self.pending_moves);
        for (moved, from, to) in pending {
            if counts.is_before(moved) {
                self.pending_moves.push((moved, from, to));
                continue;
            }
            self.moves.push_back((listing, from, to));
            if self.moves.len() > MOVES_KEPT {
                self.moves.pop_front();
            }
        }
    }

    /// How to wake every open window.
    fn all_listeners(&self) -> Vec<Listeners> {
        self.windows
            .iter()
            .filter_map(|window| window.listeners.clone())
            .collect()
    }

    /// How to wake every open window except `key`.
    fn others(&self, key: WindowKey) -> Vec<Listeners> {
        self.windows
            .iter()
            .filter(|window| window.key != key)
            .filter_map(|window| window.listeners.clone())
            .collect()
    }
}

impl Drop for Session {
    /// Stop the watch thread and wait for it, so the workspace's files
    /// and index are free once the last window goes.
    fn drop(&mut self) {
        let state = self
            .state
            .get_mut()
            .unwrap_or_else(|error| error.into_inner());
        if let Some(watch) = state.watch.take() {
            watch.finish();
        }
    }
}

/// Wake windows to apply a change another window made. Called without
/// the session's lock, so a listener may call back into the session.
fn wake(windows: Vec<Listeners>) {
    for listeners in windows {
        listeners.emit(Change::WorkFinished);
    }
}

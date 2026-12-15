//! Each Orb's browser (ADR 0011): Chrome for Testing from the toolchain
//! cache, headless, with a profile of its own in the app data, its
//! traffic through the egress proxy in browser mode, and Chrome's own
//! sandbox on. The controller drives it over `--remote-debugging-pipe`,
//! so no debugging port exists for anything on the machine to reach.
//!
//! [`OrbBrowser`] is one Orb's browser on this device. A run hands it
//! Chrome's path, its proxy pass and its scratch folder with
//! [`OrbBrowser::use_run`]; Chrome starts on the first call and closes
//! after 5 idle minutes. The model's calls ([`OrbBrowser::tabs`],
//! [`OrbBrowser::open_tab`], [`OrbBrowser::call`] and the rest) wait while
//! you hold a [`Takeover`]. The pane and the relay read frames from a
//! [`LiveView`] and send your input through the `Takeover`.
//! [`OrbBrowser::export_state`] and [`OrbBrowser::import_state`] carry the
//! sign-ins and open tabs to another device (ADR 0013).

mod cdp;
mod live;
pub mod page;
mod process;
mod site;
mod snapshot;
mod state;
mod types;
mod urls;
#[cfg(windows)]
mod windows;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};
use tokio::sync::{broadcast, watch};

use crate::toolchains::{Clock, SystemClock};
use cdp::{Cdp, CdpError, Event};
use process::{ChromeProcess, Launch};

pub use live::{Frame, LiveOptions, LiveView};
pub use page::{
    Acted, Action, Direction, PageError, PageInfo, PageTools, Pages, Snapshot, TabInfo,
};
pub use site::site_of;
pub use snapshot::{MAX_SNAPSHOT_CHARS, Sensitive, SnapshotOptions, SnapshotRef};
pub use state::{OriginStorage, StorageState, StoredCookie};
pub use types::{
    BrowserEvent, Control, Download, DownloadState, Input, KeyKind, Modifiers, MouseButton,
    MouseKind, Note, Reload, Tab, TabId,
};
pub use urls::Blocked;

/// How long Chrome may sit unused before it closes.
pub const IDLE_AFTER: Duration = Duration::from_secs(5 * 60);

/// The largest download the browser keeps.
pub const MAX_DOWNLOAD: u64 = 500 * 1024 * 1024;

/// Flags that keep Chrome away from the system's credential store, so
/// you never see a keychain prompt from an Orb's browser. Chrome then
/// encrypts the profile's cookies with a fixed key, as Playwright's do,
/// and the profile folder's owner-only permissions protect them. On macOS
/// the keychain would ask for access from a browser you never see; on
/// Linux the secret service may be missing or locked. Windows keeps
/// DPAPI, which never asks. Tests that start Chrome themselves pass these
/// too.
pub const CREDENTIAL_STORE_ARGS: &[&str] = if cfg!(target_os = "macos") {
    &["--use-mock-keychain"]
} else if cfg!(target_os = "linux") {
    &["--password-store=basic"]
} else {
    &[]
};

/// How long a form submission's cookies count as its result.
const SUBMIT_WINDOW: Duration = Duration::from_secs(60);

/// The most origins whose local storage an export reads.
const MAX_STORAGE_ORIGINS: usize = 200;

/// CDP methods the model's raw calls may not send: they reach other tabs,
/// the browser, its cookies and downloads, or open an address the
/// controller hasn't checked. The controller's own methods cover them.
const REFUSED_DOMAINS: &[&str] = &[
    "Browser.",
    "Target.",
    "Storage.",
    "SystemInfo.",
    "Tethering.",
    "Fetch.",
    "Security.",
];
const REFUSED_METHODS: &[&str] = &[
    "Page.navigate",
    "Page.setDownloadBehavior",
    "Network.setCookie",
    "Network.setCookies",
    "Network.getAllCookies",
    "Network.clearBrowserCookies",
    // Loads any URL, files included, outside the page.
    "Network.loadNetworkResource",
    "Page.stopScreencast",
    "Page.startScreencast",
    "Page.screencastFrameAck",
];

/// What went wrong in the browser.
#[derive(Debug, thiserror::Error)]
pub enum BrowserError {
    /// An Orb ID must be 1 to 64 ASCII letters, digits, `-` or `_`.
    #[error("the Orb ID {0:?} is not valid")]
    InvalidOrbId(String),
    /// Another Noura process holds this Orb's browser.
    #[error("this Orb's browser is open in another Noura process")]
    InUse,
    /// No run gave the browser its Chrome, proxy and scratch folder yet.
    #[error("no run is using this browser")]
    NoRun,
    /// The controller doesn't open this address.
    #[error("{url} {}", .reason.reason())]
    Blocked { url: String, reason: Blocked },
    #[error("no {0}")]
    UnknownTab(TabId),
    /// The model's raw CDP call names a method the controller keeps.
    #[error("{0} isn't available to browser tools")]
    Refused(String),
    /// Someone else already took over.
    #[error("someone already has control of this browser")]
    AlreadyTakenOver,
    /// Chrome didn't start.
    #[error("the browser couldn't start")]
    Launch { detail: String },
    /// Chrome closed during the call; the next call starts it again.
    #[error("the browser closed during the call")]
    Closed,
    /// Chrome didn't answer in time.
    #[error("the browser didn't answer {method} in time")]
    Timeout { method: String },
    /// Chrome refused the call.
    #[error("{method} failed: {message}")]
    Protocol { method: String, message: String },
    /// A page didn't load.
    #[error("{url} didn't load: {error}")]
    LoadFailed { url: String, error: String },
    #[error("{context}")]
    Io {
        context: &'static str,
        #[source]
        source: std::io::Error,
    },
}

impl BrowserError {
    /// A stable code for tool results.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidOrbId(_) => "invalid_orb_id",
            Self::InUse => "browser_in_use",
            Self::NoRun => "browser_no_run",
            Self::Blocked { .. } => "blocked_url",
            Self::UnknownTab(_) => "unknown_tab",
            Self::Refused(_) => "refused_method",
            Self::AlreadyTakenOver => "already_taken_over",
            Self::Launch { .. } => "browser_launch_failed",
            Self::Closed => "browser_closed",
            Self::Timeout { .. } => "browser_timeout",
            Self::Protocol { .. } => "browser_protocol",
            Self::LoadFailed { .. } => "load_failed",
            Self::Io { .. } => "io",
        }
    }

    fn io(context: &'static str) -> impl FnOnce(std::io::Error) -> Self {
        move |source| Self::Io { context, source }
    }

    fn cdp(method: &str) -> impl FnOnce(CdpError) -> Self + '_ {
        move |error| match error {
            CdpError::Closed => Self::Closed,
            CdpError::Timeout => Self::Timeout {
                method: method.to_owned(),
            },
            CdpError::Protocol { message, .. } => Self::Protocol {
                method: method.to_owned(),
                message,
            },
        }
    }
}

type Result<T> = std::result::Result<T, BrowserError>;

/// How one Orb's browser runs on this device.
#[derive(Clone)]
pub struct BrowserConfig {
    /// Noura's app data folder; the profile lives in
    /// `orbs/<orb-id>/browser` inside it.
    pub app_data: PathBuf,
    pub orb_id: String,
    /// How long Chrome may sit unused before it closes.
    pub idle_after: Duration,
    /// How often, in real time, the controller checks for idleness.
    pub idle_check_every: Duration,
    /// The largest download kept.
    pub max_download: u64,
    /// How long one CDP call may take.
    pub call_timeout: Duration,
    /// The window size in CSS pixels.
    pub window: (u32, u32),
    pub clock: Arc<dyn Clock>,
}

impl BrowserConfig {
    pub fn new(app_data: impl Into<PathBuf>, orb_id: impl Into<String>) -> Self {
        Self {
            app_data: app_data.into(),
            orb_id: orb_id.into(),
            idle_after: IDLE_AFTER,
            idle_check_every: Duration::from_secs(5),
            max_download: MAX_DOWNLOAD,
            call_timeout: Duration::from_secs(30),
            window: (1280, 800),
            clock: Arc::new(SystemClock),
        }
    }
}

/// What a run gives the browser it uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserRun {
    pub run_id: String,
    /// Chrome's executable, from `RunToolchains::ensure(Tool::Chrome)`.
    pub chrome: PathBuf,
    /// The run's browser pass, `ProxyPass::proxy_url()` of
    /// `ProxyRun::open_browser()`.
    pub proxy_url: String,
    /// The run's scratch folder; downloads land in `downloads/` inside it.
    pub scratch: PathBuf,
}

impl BrowserRun {
    fn downloads(&self) -> PathBuf {
        self.scratch.join("downloads")
    }
}

/// One Orb's browser on this device.
pub struct OrbBrowser {
    inner: Arc<Inner>,
}

struct Inner {
    config: BrowserConfig,
    profile: PathBuf,
    _lock: std::fs::File,
    run: Mutex<Option<BrowserRun>>,
    /// Held while Chrome starts or stops, so two calls never start two.
    session: tokio::sync::Mutex<Option<Arc<Session>>>,
    /// The running Chrome, for readers that mustn't wait on `session`.
    current: watch::Sender<Option<Arc<Session>>>,
    tabs: Mutex<Tabs>,
    active: watch::Sender<Option<TabId>>,
    control: watch::Sender<Control>,
    /// How many times you handed control back.
    handbacks: watch::Sender<u64>,
    last_use: Mutex<SystemTime>,
    notes: Mutex<Vec<Note>>,
    events: broadcast::Sender<BrowserEvent>,
    orb_cursor: Mutex<Option<(TabId, f64, f64)>>,
    /// Why the next start reloads the tabs, when it does.
    reload: Mutex<Option<Reload>>,
    /// http and https origins the browser's tabs visited, for an export
    /// of their local storage.
    origins: Mutex<BTreeSet<String>>,
    downloads: Mutex<HashMap<String, DownloadEntry>>,
    /// Targets the controller opened for itself, and their sessions,
    /// never listed as tabs.
    internal: Mutex<std::collections::HashSet<String>>,
}

struct Session {
    cdp: Arc<Cdp>,
    process: ChromeProcess,
    proxy_url: String,
    /// The Chrome executable this build runs.
    chrome: PathBuf,
    /// The build's version, such as `159.0.8154.59`.
    version: String,
    downloads: Mutex<PathBuf>,
}

impl Session {
    fn is_dead(&self) -> bool {
        self.process.has_exited() || self.cdp.is_closed()
    }
}

#[derive(Default)]
struct Tabs {
    next: u32,
    list: Vec<TabEntry>,
    generation: u64,
}

struct TabEntry {
    id: TabId,
    target: Option<String>,
    session: Option<String>,
    url: String,
    title: String,
    submitted: Option<Instant>,
    cookie_check: bool,
    /// The blank tab Chrome opened with, which the first `open_tab` uses
    /// rather than opening a second.
    pristine: bool,
}

impl Tabs {
    fn add(&mut self, target: Option<String>, url: String) -> TabId {
        self.next += 1;
        let id = TabId(self.next);
        self.list.push(TabEntry {
            id,
            target,
            session: None,
            url,
            title: String::new(),
            submitted: None,
            cookie_check: false,
            pristine: false,
        });
        id
    }

    fn get(&self, id: TabId) -> Option<&TabEntry> {
        self.list.iter().find(|tab| tab.id == id)
    }

    fn get_mut(&mut self, id: TabId) -> Option<&mut TabEntry> {
        self.list.iter_mut().find(|tab| tab.id == id)
    }

    fn by_target(&mut self, target: &str) -> Option<&mut TabEntry> {
        self.list
            .iter_mut()
            .find(|tab| tab.target.as_deref() == Some(target))
    }

    fn by_session(&mut self, session: &str) -> Option<&mut TabEntry> {
        self.list
            .iter_mut()
            .find(|tab| tab.session.as_deref() == Some(session))
    }
}

struct DownloadEntry {
    name: String,
    url: String,
    folder: PathBuf,
    cancelling: bool,
}

impl OrbBrowser {
    /// Opens an Orb's browser on this device: creates its folder and takes
    /// its lock. Chrome starts on the first call. Must run inside a Tokio
    /// runtime, which checks for idleness.
    pub fn open(config: BrowserConfig) -> Result<Self> {
        if !crate::folders::valid_id(&config.orb_id) {
            return Err(BrowserError::InvalidOrbId(config.orb_id.clone()));
        }
        let orbs = config.app_data.join("orbs");
        create_private_dir(&orbs)?;
        let folder = orbs.join(&config.orb_id);
        create_private_dir(&folder)?;
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(folder.join("browser.lock"))
            .map_err(BrowserError::io("couldn't open the browser's lock"))?;
        if fs2::FileExt::try_lock_exclusive(&lock).is_err() {
            return Err(BrowserError::InUse);
        }
        let profile = folder.join("browser");
        create_private_dir(&profile)?;
        tighten(&profile);
        let now = config.clock.now();
        let inner = Arc::new(Inner {
            profile,
            _lock: lock,
            run: Mutex::new(None),
            session: tokio::sync::Mutex::new(None),
            current: watch::Sender::new(None),
            tabs: Mutex::new(Tabs::default()),
            active: watch::Sender::new(None),
            control: watch::Sender::new(Control::Orb),
            handbacks: watch::Sender::new(0),
            last_use: Mutex::new(now),
            notes: Mutex::new(Vec::new()),
            events: broadcast::Sender::new(256),
            orb_cursor: Mutex::new(None),
            reload: Mutex::new(None),
            origins: Mutex::new(BTreeSet::new()),
            downloads: Mutex::new(HashMap::new()),
            internal: Mutex::new(std::collections::HashSet::new()),
            config,
        });
        tokio::spawn(idle_loop(Arc::downgrade(&inner)));
        Ok(Self { inner })
    }

    /// The Chrome profile folder: `orbs/<orb-id>/browser` in the app data.
    pub fn profile(&self) -> &Path {
        &self.inner.profile
    }

    /// Hands the browser to a run. When Chrome runs with another run's
    /// proxy or another build of Chrome, it closes, and the next call
    /// starts it with this run and reopens the tabs.
    pub async fn use_run(&self, run: BrowserRun) -> Result<()> {
        self.inner.run.lock().expect("run").replace(run.clone());
        let session = self.inner.current.borrow().clone();
        if let Some(session) = session {
            if session.proxy_url != run.proxy_url || session.chrome != run.chrome {
                self.inner.close_session(None).await;
            } else {
                self.inner.set_downloads(&session, &run).await?;
            }
        }
        Ok(())
    }

    /// The version of the build Chrome runs now, such as
    /// `159.0.8154.59`, or none while Chrome isn't running.
    pub fn version(&self) -> Option<String> {
        self.inner
            .current
            .borrow()
            .clone()
            .filter(|session| !session.is_dead())
            .map(|session| session.version.clone())
    }

    /// Whether Chrome runs a build older than `min_chrome`, the oldest
    /// build the toolchain manifest accepts.
    pub fn below_floor(&self, min_chrome: &str) -> bool {
        self.version()
            .is_some_and(|version| version_below(&version, min_chrome))
    }

    /// At a run's step boundary: when Chrome runs a build older than
    /// `min_chrome` and `run` names another build, exports the sign-ins
    /// and open tabs, restarts Chrome on `run`'s build, imports them, and
    /// returns true. A browser at or above the floor keeps running. When
    /// Chrome isn't running, `run` is simply kept for the next start.
    pub async fn restart_below_floor(&self, min_chrome: &str, run: BrowserRun) -> Result<bool> {
        let running = self.inner.current.borrow().clone();
        let Some(session) = running.filter(|session| !session.is_dead()) else {
            self.use_run(run).await?;
            return Ok(false);
        };
        if !version_below(&session.version, min_chrome) || session.chrome == run.chrome {
            return Ok(false);
        }
        let state = self.export_state().await?;
        self.close().await;
        self.use_run(run).await?;
        self.import_state(&state).await?;
        Ok(true)
    }

    /// Closes Chrome now. The tabs stay listed and reopen on the next call.
    pub async fn close(&self) {
        self.inner.close_session(None).await;
    }

    /// Whether Chrome is running.
    pub fn is_running(&self) -> bool {
        self.inner
            .current
            .borrow()
            .as_ref()
            .is_some_and(|session| !session.is_dead())
    }

    /// The main Chrome process, while it runs.
    pub fn chrome_pid(&self) -> Option<u32> {
        self.inner
            .current
            .borrow()
            .as_ref()
            .map(|session| session.process.pid())
    }

    /// The browser's events, from now on.
    pub fn events(&self) -> broadcast::Receiver<BrowserEvent> {
        self.inner.events.subscribe()
    }

    /// Who drives the browser.
    pub fn control(&self) -> Control {
        *self.inner.control.borrow()
    }

    /// The addresses of the open tabs, in order, without starting Chrome:
    /// what a move carries.
    pub fn open_addresses(&self) -> Vec<String> {
        self.inner
            .tabs
            .lock()
            .expect("tabs")
            .list
            .iter()
            .map(|tab| tab.url.clone())
            .collect()
    }

    /// Notes for the model since the last call, oldest first.
    pub fn take_notes(&self) -> Vec<Note> {
        std::mem::take(&mut *self.inner.notes.lock().expect("notes"))
    }

    // ---- The model's calls: each waits while you have control. ----------

    /// The open tabs.
    pub async fn tabs(&self) -> Result<Vec<Tab>> {
        self.inner.for_orb().await?;
        Ok(self.inner.tab_list())
    }

    /// Opens a tab on `url` and makes it active. It returns once the tab
    /// exists; the page may still be loading.
    pub async fn open_tab(&self, url: &str) -> Result<TabId> {
        let session = self.inner.for_orb().await?;
        self.inner.open_tab(&session, url).await
    }

    /// Loads `url` in a tab, and returns once the page has committed.
    pub async fn navigate(&self, tab: TabId, url: &str) -> Result<()> {
        let session = self.inner.for_orb().await?;
        self.inner.navigate(&session, tab, url).await
    }

    pub async fn close_tab(&self, tab: TabId) -> Result<()> {
        let session = self.inner.for_orb().await?;
        self.inner.close_tab(&session, tab).await
    }

    pub async fn switch_tab(&self, tab: TabId) -> Result<()> {
        let session = self.inner.for_orb().await?;
        self.inner.switch_tab(&session, tab).await
    }

    /// The active tab, if any is open.
    pub async fn active_tab(&self) -> Result<Option<TabId>> {
        self.inner.for_orb().await?;
        Ok(*self.inner.active.borrow())
    }

    /// Sends a CDP command to a tab, for the browser tools (ticket 27).
    /// Methods that reach other tabs, the browser, cookies, downloads or
    /// navigation are refused; the controller's own methods cover those.
    pub async fn call(&self, tab: TabId, method: &str, params: Value) -> Result<Value> {
        if REFUSED_DOMAINS
            .iter()
            .any(|domain| method.starts_with(domain))
            || REFUSED_METHODS.contains(&method)
        {
            return Err(BrowserError::Refused(method.to_owned()));
        }
        let session = self.inner.for_orb().await?;
        let target = self.inner.tab_session(&session, tab).await?;
        session
            .cdp
            .call(method, params, Some(&target))
            .await
            .map_err(BrowserError::cdp(method))
    }

    /// Sends the model's input to a tab. The pane shows the Orb's cursor
    /// where its last mouse event went.
    pub async fn input(&self, tab: TabId, input: Input) -> Result<()> {
        let session = self.inner.for_orb().await?;
        if let Input::Mouse { x, y, .. } | Input::Wheel { x, y, .. } = &input {
            *self.inner.orb_cursor.lock().expect("cursor") = Some((tab, *x, *y));
        }
        self.inner.dispatch(&session, tab, &input).await
    }

    // ---- Sign-ins --------------------------------------------------------

    /// Every cookie, HttpOnly ones included, each visited origin's local
    /// storage, and the open tabs. The result is a credential: keep it out
    /// of workspace files, logs and SQLite.
    pub async fn export_state(&self) -> Result<StorageState> {
        let session = self.inner.ensure_session().await?;
        state::export(&self.inner, &session).await
    }

    /// Replaces the profile with a fresh one that holds `state`'s cookies
    /// and local storage, then reopens its tabs.
    pub async fn import_state(&self, state: &StorageState) -> Result<()> {
        state::import(&self.inner, state).await
    }

    // ---- The live view ---------------------------------------------------

    /// Streams the active tab, at most `options.max_fps` frames a second.
    /// It follows tab switches and restarts, and stops when dropped.
    pub async fn live_view(&self, options: LiveOptions) -> Result<LiveView> {
        self.inner.ensure_session().await?;
        Ok(live::start(self.inner.clone(), options))
    }

    /// Gives you the mouse and keyboard. The model's calls wait until the
    /// `Takeover` drops.
    pub fn take_over(&self) -> Result<Takeover> {
        let mut taken = false;
        self.inner.control.send_if_modified(|control| {
            if *control == Control::You {
                return false;
            }
            *control = Control::You;
            taken = true;
            true
        });
        if !taken {
            return Err(BrowserError::AlreadyTakenOver);
        }
        self.inner.touch();
        let _ = self.inner.events.send(BrowserEvent::Control(Control::You));
        Ok(Takeover {
            inner: self.inner.clone(),
        })
    }
}

/// You have control. Dropping it, which the pane's Done does, hands
/// control back to the Orb.
pub struct Takeover {
    inner: Arc<Inner>,
}

impl Takeover {
    /// Sends your input to the active tab.
    pub async fn input(&self, input: Input) -> Result<()> {
        self.inner.touch();
        let session = self.inner.ensure_session().await?;
        let tab = self.active_or_new(&session).await?;
        self.inner.dispatch(&session, tab, &input).await
    }

    /// Loads `url` in the active tab, or opens a tab on it when none is
    /// open.
    pub async fn navigate(&self, url: &str) -> Result<()> {
        self.inner.touch();
        let session = self.inner.ensure_session().await?;
        let active = *self.inner.active.borrow();
        match active {
            Some(tab) => self.inner.navigate(&session, tab, url).await,
            None => self.inner.open_tab(&session, url).await.map(|_| ()),
        }
    }

    pub async fn switch_tab(&self, tab: TabId) -> Result<()> {
        self.inner.touch();
        let session = self.inner.ensure_session().await?;
        self.inner.switch_tab(&session, tab).await
    }

    async fn active_or_new(&self, session: &Arc<Session>) -> Result<TabId> {
        let active = *self.inner.active.borrow();
        match active {
            Some(tab) => Ok(tab),
            None => self.inner.open_tab(session, "about:blank").await,
        }
    }
}

impl Drop for Takeover {
    fn drop(&mut self) {
        self.inner.touch();
        self.inner.control.send_replace(Control::Orb);
        self.inner.handbacks.send_modify(|count| *count += 1);
        let _ = self.inner.events.send(BrowserEvent::Control(Control::Orb));
    }
}

impl Inner {
    fn touch(&self) {
        *self.last_use.lock().expect("last use") = self.config.clock.now();
    }

    fn note(&self, note: Note) {
        self.notes.lock().expect("notes").push(note);
    }

    fn tab_list(&self) -> Vec<Tab> {
        let active = *self.active.borrow();
        self.tabs
            .lock()
            .expect("tabs")
            .list
            .iter()
            .map(|tab| Tab {
                id: tab.id,
                url: tab.url.clone(),
                title: tab.title.clone(),
                active: Some(tab.id) == active,
            })
            .collect()
    }

    /// Waits while you have control, then makes sure Chrome runs.
    async fn for_orb(self: &Arc<Self>) -> Result<Arc<Session>> {
        let mut control = self.control.subscribe();
        let _ = control.wait_for(|control| *control == Control::Orb).await;
        self.touch();
        self.ensure_session().await
    }

    /// The running Chrome, started when it isn't running, and started again
    /// when it crashed.
    async fn ensure_session(self: &Arc<Self>) -> Result<Arc<Session>> {
        let mut guard = self.session.lock().await;
        if let Some(session) = guard.as_ref() {
            if !session.is_dead() {
                return Ok(session.clone());
            }
            *guard = None;
            self.current.send_replace(None);
            self.reload
                .lock()
                .expect("reload")
                .get_or_insert(Reload::Crashed);
        }
        let run = self
            .run
            .lock()
            .expect("run")
            .clone()
            .ok_or(BrowserError::NoRun)?;
        let generation = {
            let mut tabs = self.tabs.lock().expect("tabs");
            tabs.generation += 1;
            for tab in &mut tabs.list {
                tab.target = None;
                tab.session = None;
            }
            tabs.generation
        };
        let session = self.launch(&run, generation).await?;
        *guard = Some(session.clone());
        self.current.send_replace(Some(session.clone()));
        let urls: Vec<(TabId, String)> = self
            .tabs
            .lock()
            .expect("tabs")
            .list
            .iter()
            .map(|tab| (tab.id, tab.url.clone()))
            .collect();
        if let Err(error) = self.restore_tabs(&session, urls).await {
            *guard = None;
            self.current.send_replace(None);
            session.process.kill(Duration::from_secs(5)).await;
            return Err(error);
        }
        if let Some(reason) = self.reload.lock().expect("reload").take() {
            let reopened = !self.tabs.lock().expect("tabs").list.is_empty();
            if reopened {
                self.note(Note::Reloaded { reason });
            }
        }
        let _ = self.events.send(BrowserEvent::Started {
            pid: session.process.pid(),
        });
        Ok(session)
    }

    async fn launch(self: &Arc<Self>, run: &BrowserRun, generation: u64) -> Result<Arc<Session>> {
        let launch = Launch {
            executable: run.chrome.clone(),
            profile: self.profile.clone(),
            proxy_url: run.proxy_url.clone(),
            window: self.config.window,
        };
        let (process, pipes) = process::spawn(&launch).map_err(|error| BrowserError::Launch {
            detail: error.to_string(),
        })?;
        let cdp = Cdp::new(pipes.to_chrome, pipes.from_chrome, self.config.call_timeout);
        let events = cdp.subscribe(|_| true);
        let ready = cdp
            .call_within(
                "Browser.getVersion",
                json!({}),
                None,
                Duration::from_secs(60),
            )
            .await;
        let ready = match ready {
            Ok(ready) => ready,
            Err(error) => {
                let _ = cdp
                    .call_within("Browser.close", json!({}), None, Duration::from_secs(1))
                    .await;
                let _ = process.kill(Duration::from_secs(5)).await;
                return Err(BrowserError::Launch {
                    detail: format!("Chrome didn't answer: {error:?}"),
                });
            }
        };
        // `product` reads `Chrome/159.0.8154.59`.
        let version = ready["product"]
            .as_str()
            .unwrap_or_default()
            .strip_prefix("Chrome/")
            .unwrap_or_default()
            .to_owned();
        let session = Arc::new(Session {
            cdp,
            process,
            proxy_url: run.proxy_url.clone(),
            chrome: run.chrome.clone(),
            version,
            downloads: Mutex::new(run.downloads()),
        });
        tokio::spawn(event_loop(
            Arc::downgrade(self),
            session.cdp.clone(),
            generation,
            events,
        ));
        let setup = async {
            session
                .cdp
                .call("Target.setDiscoverTargets", json!({"discover": true}), None)
                .await
                .map_err(BrowserError::cdp("Target.setDiscoverTargets"))?;
            self.set_downloads(&session, run).await
        };
        if let Err(error) = setup.await {
            session.process.kill(Duration::from_secs(5)).await;
            return Err(error);
        }
        Ok(session)
    }

    async fn set_downloads(&self, session: &Session, run: &BrowserRun) -> Result<()> {
        let folder = run.downloads();
        std::fs::create_dir_all(&folder)
            .map_err(BrowserError::io("couldn't create the downloads folder"))?;
        session
            .cdp
            .call(
                "Browser.setDownloadBehavior",
                json!({
                    "behavior": "allowAndName",
                    "downloadPath": folder,
                    "eventsEnabled": true,
                }),
                None,
            )
            .await
            .map_err(BrowserError::cdp("Browser.setDownloadBehavior"))?;
        *session.downloads.lock().expect("downloads") = folder;
        Ok(())
    }

    /// Gives each listed tab a page again: the first reuses the blank tab
    /// Chrome opened with, the others open beside it. With nothing listed,
    /// Chrome's own tabs become the list.
    async fn restore_tabs(&self, session: &Session, urls: Vec<(TabId, String)>) -> Result<()> {
        let targets = session
            .cdp
            .call("Target.getTargets", json!({}), None)
            .await
            .map_err(BrowserError::cdp("Target.getTargets"))?;
        let internal = self.internal.lock().expect("internal").clone();
        let pages: Vec<(String, String)> = targets["targetInfos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|info| info["type"] == "page")
            .filter(|info| {
                info["targetId"]
                    .as_str()
                    .is_some_and(|target| !internal.contains(target))
            })
            .map(|info| {
                (
                    info["targetId"].as_str().unwrap_or_default().to_owned(),
                    info["url"].as_str().unwrap_or_default().to_owned(),
                )
            })
            .collect();
        if urls.is_empty() {
            for (target, url) in pages {
                let tab = {
                    let mut tabs = self.tabs.lock().expect("tabs");
                    let tab = tabs.add(Some(target), url.clone());
                    if let Some(entry) = tabs.get_mut(tab) {
                        entry.pristine = url == "about:blank";
                    }
                    tab
                };
                // A target can go between the listing and the attach.
                if self.attach(session, tab).await.is_err() {
                    self.forget_tab(tab);
                    continue;
                }
                self.active.send_if_modified(|active| {
                    let first = active.is_none();
                    if first {
                        *active = Some(tab);
                    }
                    first
                });
            }
            return Ok(());
        }
        // Each tab opens fresh. Chrome's startup tab may still be loading
        // its first page, which can cut short a load sent to it, so it
        // closes once the others exist.
        for (tab, url) in urls {
            let url = match urls::check_open(&url) {
                Ok(url) => url,
                Err(_) => "about:blank".to_owned(),
            };
            self.open_target(session, tab, &url).await?;
        }
        for (target, _) in pages {
            let _ = session
                .cdp
                .call("Target.closeTarget", json!({"targetId": target}), None)
                .await;
        }
        let active = *self.active.borrow();
        let first = self
            .tabs
            .lock()
            .expect("tabs")
            .list
            .first()
            .map(|tab| tab.id);
        match active {
            Some(tab) if self.tabs.lock().expect("tabs").get(tab).is_some() => {
                self.activate(session, tab).await.ok();
            }
            _ => {
                self.active.send_replace(first);
            }
        }
        Ok(())
    }

    /// Opens a page on `url` for `tab` and attaches to it. The page starts
    /// on `url` itself: a page created blank is still committing that
    /// blank load when a navigation sent right after reaches it, and on
    /// Windows the late commit cancels the navigation. A page whose
    /// renderer never answers the attach, as happens under emulation on
    /// Windows on Arm, closes and opens again, up to three times. A load
    /// that fails leaves the tab on Chrome's error page.
    async fn open_target(&self, session: &Session, tab: TabId, url: &str) -> Result<()> {
        let mut attempts = 0;
        loop {
            attempts += 1;
            let created = session
                .cdp
                .call("Target.createTarget", json!({"url": url}), None)
                .await
                .map_err(BrowserError::cdp("Target.createTarget"))?;
            let target = created["targetId"].as_str().unwrap_or_default().to_owned();
            self.set_target(tab, &target);
            if let Some(entry) = self.tabs.lock().expect("tabs").get_mut(tab) {
                entry.url = url.to_owned();
            }
            match self.attach(session, tab).await {
                Err(BrowserError::Timeout { .. }) if attempts < 3 => {
                    // Unlink first, so Chrome's report that the target went
                    // doesn't close the tab itself.
                    if let Some(entry) = self.tabs.lock().expect("tabs").get_mut(tab) {
                        entry.target = None;
                        entry.session = None;
                    }
                    let _ = session
                        .cdp
                        .call("Target.closeTarget", json!({"targetId": target}), None)
                        .await;
                }
                outcome => return outcome.map(|_| ()),
            }
        }
    }

    fn set_target(&self, tab: TabId, target: &str) {
        if let Some(entry) = self.tabs.lock().expect("tabs").get_mut(tab) {
            entry.target = Some(target.to_owned());
            entry.session = None;
        }
    }

    /// Attaches to a tab's page and turns on the network events the
    /// controller watches.
    async fn attach(&self, session: &Session, tab: TabId) -> Result<String> {
        let target = self
            .tabs
            .lock()
            .expect("tabs")
            .get(tab)
            .and_then(|entry| entry.target.clone())
            .ok_or(BrowserError::UnknownTab(tab))?;
        let attached = session
            .cdp
            .call(
                "Target.attachToTarget",
                json!({"targetId": target, "flatten": true}),
                None,
            )
            .await
            .map_err(BrowserError::cdp("Target.attachToTarget"))?;
        let id = attached["sessionId"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        // A command that reaches a new tab while its first page swaps
        // renderer processes can go unanswered, as seen under emulation on
        // Windows on Arm. Turning network events on is idempotent, so the
        // controller asks again in 10-second slices. Only the live view
        // needs the Page domain, and turns it on itself.
        let mut outcome = Err(CdpError::Timeout);
        for _ in 0..2 {
            outcome = session
                .cdp
                .call_within(
                    "Network.enable",
                    json!({}),
                    Some(&id),
                    Duration::from_secs(10),
                )
                .await;
            if !matches!(outcome, Err(CdpError::Timeout)) {
                break;
            }
        }
        outcome.map_err(BrowserError::cdp("Network.enable"))?;
        if let Some(entry) = self.tabs.lock().expect("tabs").get_mut(tab) {
            entry.session = Some(id.clone());
        }
        Ok(id)
    }

    /// The CDP session of a tab, attaching when needed.
    async fn tab_session(&self, session: &Session, tab: TabId) -> Result<String> {
        let existing = {
            let tabs = self.tabs.lock().expect("tabs");
            let entry = tabs.get(tab).ok_or(BrowserError::UnknownTab(tab))?;
            entry.session.clone()
        };
        match existing {
            Some(id) => Ok(id),
            None => self.attach(session, tab).await,
        }
    }

    async fn open_tab(&self, session: &Session, url: &str) -> Result<TabId> {
        let url = self.check(url)?;
        // The blank tab Chrome started with gives its number to the first
        // tab opened, and closes.
        let pristine = {
            let tabs = self.tabs.lock().expect("tabs");
            match tabs.list.as_slice() {
                [only] if only.pristine && only.url == "about:blank" => {
                    Some((only.id, only.target.clone()))
                }
                _ => None,
            }
        };
        let tab = match &pristine {
            Some((tab, _)) => *tab,
            None => self.tabs.lock().expect("tabs").add(None, url.clone()),
        };
        if let Some(entry) = self.tabs.lock().expect("tabs").get_mut(tab) {
            entry.pristine = false;
        }
        if let Err(error) = self.open_target(session, tab, &url).await {
            if pristine.is_none() {
                self.forget_tab(tab);
            }
            return Err(error);
        }
        if let Some((_, Some(old))) = pristine {
            let _ = session
                .cdp
                .call("Target.closeTarget", json!({"targetId": old}), None)
                .await;
        }
        self.activate(session, tab).await?;
        let _ = self.events.send(BrowserEvent::Tabs);
        Ok(tab)
    }

    fn check(&self, url: &str) -> Result<String> {
        urls::check_open(url).map_err(|reason| BrowserError::Blocked {
            url: url.to_owned(),
            reason,
        })
    }

    async fn navigate(&self, session: &Session, tab: TabId, url: &str) -> Result<()> {
        let url = self.check(url)?;
        self.navigate_session(session, tab, &url).await
    }

    async fn navigate_session(&self, session: &Session, tab: TabId, url: &str) -> Result<()> {
        let id = self.tab_session(session, tab).await?;
        let result = session
            .cdp
            .call("Page.navigate", json!({"url": url}), Some(&id))
            .await
            .map_err(BrowserError::cdp("Page.navigate"))?;
        // Another load replaced this one: a download, or Chrome falling
        // back to http after trying https. The tab is wherever that went.
        if let Some(error) = result["errorText"]
            .as_str()
            .filter(|text| !text.is_empty() && *text != "net::ERR_ABORTED")
        {
            return Err(BrowserError::LoadFailed {
                url: url.to_owned(),
                error: error.to_owned(),
            });
        }
        if let Some(entry) = self.tabs.lock().expect("tabs").get_mut(tab) {
            entry.url = url.to_owned();
            entry.pristine = false;
        }
        Ok(())
    }

    async fn close_tab(&self, session: &Session, tab: TabId) -> Result<()> {
        let target = self
            .tabs
            .lock()
            .expect("tabs")
            .get(tab)
            .ok_or(BrowserError::UnknownTab(tab))?
            .target
            .clone();
        if let Some(target) = target {
            session
                .cdp
                .call("Target.closeTarget", json!({"targetId": target}), None)
                .await
                .map_err(BrowserError::cdp("Target.closeTarget"))?;
        }
        self.forget_tab(tab);
        Ok(())
    }

    fn forget_tab(&self, tab: TabId) {
        let next = {
            let mut tabs = self.tabs.lock().expect("tabs");
            tabs.list.retain(|entry| entry.id != tab);
            tabs.list.last().map(|entry| entry.id)
        };
        self.active.send_if_modified(|active| {
            if *active == Some(tab) {
                *active = next;
                return true;
            }
            false
        });
        let _ = self.events.send(BrowserEvent::Tabs);
    }

    async fn switch_tab(&self, session: &Session, tab: TabId) -> Result<()> {
        if self.tabs.lock().expect("tabs").get(tab).is_none() {
            return Err(BrowserError::UnknownTab(tab));
        }
        self.activate(session, tab).await
    }

    async fn activate(&self, session: &Session, tab: TabId) -> Result<()> {
        let target = self
            .tabs
            .lock()
            .expect("tabs")
            .get(tab)
            .and_then(|entry| entry.target.clone())
            .ok_or(BrowserError::UnknownTab(tab))?;
        session
            .cdp
            .call("Target.activateTarget", json!({"targetId": target}), None)
            .await
            .map_err(BrowserError::cdp("Target.activateTarget"))?;
        self.active.send_replace(Some(tab));
        let _ = self.events.send(BrowserEvent::Tabs);
        Ok(())
    }

    async fn dispatch(&self, session: &Session, tab: TabId, input: &Input) -> Result<()> {
        let id = self.tab_session(session, tab).await?;
        let (method, params) = live::input_command(input);
        session
            .cdp
            .call(method, params, Some(&id))
            .await
            .map_err(BrowserError::cdp(method))?;
        Ok(())
    }

    /// Stops Chrome. With a reason, the next start reloads the tabs with a
    /// note for the model.
    async fn close_session(&self, reason: Option<Reload>) {
        let mut guard = self.session.lock().await;
        let Some(session) = guard.take() else {
            return;
        };
        self.current.send_replace(None);
        self.tabs.lock().expect("tabs").generation += 1;
        if let Some(reason) = reason {
            *self.reload.lock().expect("reload") = Some(reason);
        }
        let _ = session
            .cdp
            .call_within("Browser.close", json!({}), None, Duration::from_secs(5))
            .await;
        if tokio::time::timeout(Duration::from_secs(10), session.process.exited())
            .await
            .is_err()
        {
            tracing::debug!("Chrome didn't close in time; ending it");
        }
        session.process.kill(Duration::from_secs(5)).await;
        drop(guard);
        let _ = self.events.send(BrowserEvent::Closed);
    }

    /// Whether the session of `generation` is the one starting or
    /// running, rather than one the controller closed.
    fn is_live(&self, generation: u64) -> bool {
        self.tabs.lock().expect("tabs").generation == generation
    }
}

/// Closes Chrome once nothing used it for `idle_after` and you don't hold
/// control.
async fn idle_loop(inner: Weak<Inner>) {
    let every = match inner.upgrade() {
        Some(inner) => inner.config.idle_check_every,
        None => return,
    };
    loop {
        tokio::time::sleep(every).await;
        let Some(inner) = inner.upgrade() else {
            return;
        };
        if *inner.control.borrow() == Control::You || inner.current.borrow().is_none() {
            continue;
        }
        let last = *inner.last_use.lock().expect("last use");
        let idle = inner
            .config
            .clock
            .now()
            .duration_since(last)
            .unwrap_or_default();
        if idle >= inner.config.idle_after {
            inner.close_session(Some(Reload::Idle)).await;
        }
    }
}

/// Reads Chrome's events for one session: tabs, downloads, form
/// submissions and `file://` requests.
async fn event_loop(
    inner: Weak<Inner>,
    cdp: Arc<Cdp>,
    generation: u64,
    mut events: tokio::sync::mpsc::UnboundedReceiver<Arc<Event>>,
) {
    while let Some(event) = events.recv().await {
        let Some(inner) = inner.upgrade() else {
            return;
        };
        if !inner.is_live(generation) {
            return;
        }
        handle_event(&inner, &cdp, generation, &event).await;
    }
    // The pipe closed. A close the controller asked for took the session
    // out first; otherwise Chrome stopped on its own.
    if let Some(inner) = inner.upgrade()
        && inner.is_live(generation)
    {
        let _ = inner.events.send(BrowserEvent::Crashed);
    }
}

async fn handle_event(inner: &Arc<Inner>, cdp: &Arc<Cdp>, generation: u64, event: &Event) {
    let params = &event.params;
    match event.method.as_str() {
        "Target.targetCreated" => {
            let info = &params["targetInfo"];
            // Tabs the controller opens carry no opener and are listed by
            // the code that opened them. A page's own new tabs carry one.
            if info["type"] != "page" || info["openerId"].as_str().is_none() {
                return;
            }
            let target = info["targetId"].as_str().unwrap_or_default().to_owned();
            let url = info["url"].as_str().unwrap_or_default().to_owned();
            let tab = {
                let mut tabs = inner.tabs.lock().expect("tabs");
                if tabs.generation != generation || tabs.by_target(&target).is_some() {
                    return;
                }
                tabs.add(Some(target), url.clone())
            };
            inner.note(Note::TabOpened { tab, url });
            let _ = inner.events.send(BrowserEvent::Tabs);
            let session = inner.current.borrow().clone();
            if let Some(session) = session {
                let inner = inner.clone();
                tokio::spawn(async move {
                    let _ = inner.attach(&session, tab).await;
                });
            }
        }
        "Target.targetInfoChanged" => {
            let info = &params["targetInfo"];
            if info["type"] != "page" {
                return;
            }
            let target = info["targetId"].as_str().unwrap_or_default();
            let url = info["url"].as_str().unwrap_or_default().to_owned();
            let title = info["title"].as_str().unwrap_or_default().to_owned();
            let (tab, session) = {
                let mut tabs = inner.tabs.lock().expect("tabs");
                let Some(entry) = tabs.by_target(target) else {
                    return;
                };
                let moved = entry.url != url;
                if moved {
                    entry.pristine = false;
                }
                entry.url = url.clone();
                entry.title = title;
                if moved {
                    let _ = inner.events.send(BrowserEvent::Tabs);
                }
                (entry.id, entry.session.clone())
            };
            if let Ok(parsed) = url::Url::parse(&url)
                && matches!(parsed.scheme(), "http" | "https")
            {
                inner
                    .origins
                    .lock()
                    .expect("origins")
                    .insert(parsed.origin().ascii_serialization());
            }
            if let Err(reason) = urls::page_allowed(&url) {
                inner.note(Note::Blocked {
                    url: url.clone(),
                    reason,
                });
                if let Some(session) = session {
                    let cdp = cdp.clone();
                    let target = target.to_owned();
                    tokio::spawn(leave_blocked_page(cdp, session, target));
                }
                if let Some(entry) = inner.tabs.lock().expect("tabs").get_mut(tab) {
                    entry.url = "about:blank".into();
                }
            }
        }
        "Target.targetDestroyed" => {
            let target = params["targetId"].as_str().unwrap_or_default();
            let tab = inner
                .tabs
                .lock()
                .expect("tabs")
                .by_target(target)
                .map(|entry| entry.id);
            if let Some(tab) = tab {
                inner.forget_tab(tab);
            }
        }
        "Target.detachedFromTarget" => {
            if let Some(session) = params["sessionId"].as_str()
                && let Some(entry) = inner.tabs.lock().expect("tabs").by_session(session)
            {
                entry.session = None;
            }
        }
        "Network.requestWillBeSent" => {
            let Some(session) = &event.session else {
                return;
            };
            let mut tabs = inner.tabs.lock().expect("tabs");
            let Some(entry) = tabs.by_session(session) else {
                return;
            };
            if params["request"]["method"] == "POST" {
                entry.submitted = Some(Instant::now());
            } else if params["type"] == "Document"
                && params["redirectResponse"].is_null()
                // A page's main frame has the page's target ID.
                && params["frameId"].as_str() == entry.target.as_deref()
            {
                // A new page load that isn't the submission's redirect
                // ends its window.
                entry.submitted = None;
            }
        }
        "Network.responseReceivedExtraInfo" => {
            let sets_cookie = params["headers"].as_object().is_some_and(|headers| {
                headers
                    .keys()
                    .any(|key| key.eq_ignore_ascii_case("set-cookie"))
            });
            let Some(session) = &event.session else {
                return;
            };
            if !sets_cookie {
                return;
            }
            let tab = {
                let mut tabs = inner.tabs.lock().expect("tabs");
                let Some(entry) = tabs.by_session(session) else {
                    return;
                };
                let recent = entry
                    .submitted
                    .is_some_and(|at| at.elapsed() < SUBMIT_WINDOW);
                if !recent || entry.cookie_check {
                    return;
                }
                entry.cookie_check = true;
                entry.id
            };
            // The cookie store takes the response's cookies a moment after
            // the headers arrive, and a redirect may follow; the report goes
            // once both settle.
            let inner = inner.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(500)).await;
                let host = {
                    let mut tabs = inner.tabs.lock().expect("tabs");
                    let Some(entry) = tabs.get_mut(tab) else {
                        return;
                    };
                    entry.cookie_check = false;
                    url::Url::parse(&entry.url)
                        .ok()
                        .and_then(|url| url.host_str().map(str::to_owned))
                };
                if let Some(host) = host {
                    let _ = inner.events.send(BrowserEvent::CookiesChanged { host });
                }
            });
        }
        "Browser.downloadWillBegin" => {
            let guid = params["guid"].as_str().unwrap_or_default().to_owned();
            let name = params["suggestedFilename"]
                .as_str()
                .unwrap_or("download")
                .to_owned();
            let url = params["url"].as_str().unwrap_or_default().to_owned();
            let folder = inner
                .current
                .borrow()
                .as_ref()
                .map(|session| session.downloads.lock().expect("downloads").clone());
            let Some(folder) = folder else {
                return;
            };
            inner.downloads.lock().expect("downloads").insert(
                guid,
                DownloadEntry {
                    name: name.clone(),
                    url: url.clone(),
                    folder,
                    cancelling: false,
                },
            );
            let _ = inner.events.send(BrowserEvent::Download(Download {
                name,
                url,
                state: DownloadState::Started,
            }));
        }
        "Browser.downloadProgress" => download_progress(inner, cdp, params),
        _ => {}
    }
}

/// Sends a tab on a blocked address to `about:blank`. A load that was
/// still failing can commit its error page after the first try, so the
/// controller checks and tries again.
async fn leave_blocked_page(cdp: Arc<Cdp>, session: String, target: String) {
    for _ in 0..5 {
        let _ = cdp
            .call("Page.stopLoading", json!({}), Some(&session))
            .await;
        let _ = cdp
            .call(
                "Page.navigate",
                json!({"url": "about:blank"}),
                Some(&session),
            )
            .await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let Ok(info) = cdp
            .call("Target.getTargetInfo", json!({"targetId": target}), None)
            .await
        else {
            return;
        };
        if info["targetInfo"]["url"] == "about:blank" {
            return;
        }
    }
}

fn download_progress(inner: &Arc<Inner>, cdp: &Arc<Cdp>, params: &Value) {
    let guid = params["guid"].as_str().unwrap_or_default().to_owned();
    let total = params["totalBytes"].as_f64().unwrap_or(0.0) as u64;
    let received = params["receivedBytes"].as_f64().unwrap_or(0.0) as u64;
    let state = params["state"].as_str().unwrap_or_default();
    let max = inner.config.max_download;
    let mut downloads = inner.downloads.lock().expect("downloads");
    let Some(entry) = downloads.get_mut(&guid) else {
        return;
    };
    match state {
        "inProgress" if (total > max || received > max) && !entry.cancelling => {
            entry.cancelling = true;
            let reason = format!(
                "it's larger than the {} MB a download may take",
                max / (1024 * 1024)
            );
            inner.note(Note::DownloadCancelled {
                name: entry.name.clone(),
                reason: reason.clone(),
            });
            let _ = inner.events.send(BrowserEvent::Download(Download {
                name: entry.name.clone(),
                url: entry.url.clone(),
                state: DownloadState::Cancelled { reason },
            }));
            let cdp = cdp.clone();
            tokio::spawn(async move {
                let _ = cdp
                    .call("Browser.cancelDownload", json!({"guid": guid}), None)
                    .await;
            });
        }
        "completed" => {
            let entry = downloads.remove(&guid).expect("the download");
            drop(downloads);
            let from = entry.folder.join(&guid);
            let to = unique_path(&entry.folder, &entry.name);
            let bytes = std::fs::metadata(&from)
                .map(|meta| meta.len())
                .unwrap_or(received);
            let path = match std::fs::rename(&from, &to) {
                Ok(()) => to,
                Err(_) => from,
            };
            inner.note(Note::DownloadFinished {
                path: path.clone(),
                bytes,
            });
            let _ = inner.events.send(BrowserEvent::Download(Download {
                name: entry.name,
                url: entry.url,
                state: DownloadState::Finished { path, bytes },
            }));
        }
        "canceled" => {
            let entry = downloads.remove(&guid).expect("the download");
            drop(downloads);
            let _ = std::fs::remove_file(entry.folder.join(&guid));
            if !entry.cancelling {
                let reason = "the download stopped".to_owned();
                inner.note(Note::DownloadCancelled {
                    name: entry.name.clone(),
                    reason: reason.clone(),
                });
                let _ = inner.events.send(BrowserEvent::Download(Download {
                    name: entry.name,
                    url: entry.url,
                    state: DownloadState::Cancelled { reason },
                }));
            }
        }
        _ => {}
    }
}

/// `name` in `folder`, or `name (2)`, `name (3)` and so on when taken.
/// Chrome's suggested name holds no path separator.
fn unique_path(folder: &Path, name: &str) -> PathBuf {
    let name = name.trim_start_matches('.');
    let name = if name.is_empty() { "download" } else { name };
    let first = folder.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, format!(".{extension}")),
        _ => (name, String::new()),
    };
    (2..)
        .map(|n| folder.join(format!("{stem} ({n}){extension}")))
        .find(|path| !path.exists())
        .expect("a free name")
}

/// Makes an existing profile owner-only, as Chrome now creates it: a
/// profile from an older build, or one a copy left wider. Best effort;
/// the folders above it are owner-only either way.
fn tighten(profile: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut pending = vec![profile.to_owned()];
        while let Some(folder) = pending.pop() {
            let Ok(entries) = std::fs::read_dir(&folder) else {
                continue;
            };
            for entry in entries.flatten() {
                // Chrome's singleton lock and socket are symlinks; their
                // targets aren't the profile's.
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                let mode = if kind.is_dir() {
                    pending.push(entry.path());
                    0o700
                } else if kind.is_file() {
                    0o600
                } else {
                    continue;
                };
                let _ =
                    std::fs::set_permissions(entry.path(), std::fs::Permissions::from_mode(mode));
            }
        }
    }
    #[cfg(not(unix))]
    let _ = profile;
}

fn create_private_dir(folder: &Path) -> Result<()> {
    std::fs::create_dir_all(folder)
        .map_err(BrowserError::io("couldn't create the browser's folder"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))
            .map_err(BrowserError::io("couldn't protect the browser's folder"))?;
    }
    Ok(())
}

/// Whether the Chrome build `version`, such as `159.0.8154.59`, is older
/// than `floor`. Both are dot-separated numbers; a missing part counts as
/// zero.
pub fn version_below(version: &str, floor: &str) -> bool {
    fn parts(text: &str) -> Vec<u64> {
        text.split('.')
            .map(|part| part.trim().parse::<u64>().unwrap_or(0))
            .collect()
    }
    let (version, floor) = (parts(version), parts(floor));
    let length = version.len().max(floor.len());
    for index in 0..length {
        let a = version.get(index).copied().unwrap_or(0);
        let b = floor.get(index).copied().unwrap_or(0);
        if a != b {
            return a < b;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_their_parts() {
        assert!(version_below("159.0.8154.59", "160.0.0.0"));
        assert!(version_below("159.0.8154.59", "159.0.8154.60"));
        assert!(!version_below("159.0.8154.59", "159.0.8154.59"));
        assert!(!version_below("160.0.8195.19", "159.0.8154.59"));
        assert!(version_below("159.0.8154", "159.0.8154.1"));
    }

    #[test]
    fn downloads_never_replace_a_file() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(
            unique_path(folder.path(), "a.pdf"),
            folder.path().join("a.pdf")
        );
        std::fs::write(folder.path().join("a.pdf"), "").unwrap();
        assert_eq!(
            unique_path(folder.path(), "a.pdf"),
            folder.path().join("a (2).pdf")
        );
        assert_eq!(
            unique_path(folder.path(), ".hidden"),
            folder.path().join("hidden")
        );
        assert_eq!(
            unique_path(folder.path(), ""),
            folder.path().join("download")
        );
    }

    #[test]
    fn flags_name_the_pipe_the_proxy_and_no_port() {
        let launch = Launch {
            executable: "chrome".into(),
            profile: "/data/orbs/a/browser".into(),
            proxy_url: "http://127.0.0.1:4100".into(),
            window: (1280, 800),
        };
        let args = launch.args();
        assert!(args.contains(&"--remote-debugging-pipe".to_owned()));
        assert!(args.contains(&"--headless".to_owned()));
        assert!(args.contains(&"--proxy-server=http://127.0.0.1:4100".to_owned()));
        assert!(args.contains(&"--proxy-bypass-list=<-loopback>".to_owned()));
        assert!(args.iter().any(|arg| arg.starts_with("--user-data-dir=")));
        // No keychain or secret-service prompt, ever.
        if cfg!(target_os = "macos") {
            assert!(args.contains(&"--use-mock-keychain".to_owned()));
        }
        if cfg!(target_os = "linux") {
            assert!(args.contains(&"--password-store=basic".to_owned()));
        }
        if cfg!(windows) {
            assert!(
                !args
                    .iter()
                    .any(|arg| arg.contains("mock-keychain") || arg.contains("password-store"))
            );
            assert!(args.contains(&"--disable-features=AutoDeElevate".to_owned()));
        }
        for arg in &args {
            assert!(!arg.starts_with("--remote-debugging-port"), "{arg}");
            assert!(!arg.starts_with("--remote-debugging-address"), "{arg}");
            assert!(!arg.contains("no-sandbox"), "{arg}");
        }
    }
}

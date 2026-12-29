//! The plugins service's interface: the one lock around [`Plugins`], and
//! the frame windows draw from.
//!
//! Each method takes the lock for one operation and lets it go before it
//! returns, so no caller holds the lock across another call, and none
//! can call into the service while it holds it. A method that changed
//! what the plugins show makes a new [`PluginFrame`] before it lets the
//! lock go, so a frame is never older than the last change. Reading the
//! frame takes only the frame's own lock, but [`PluginService::poll`],
//! which each window calls before it draws, takes the service's lock. So
//! nothing compiles, loads or starts a plugin while it holds the lock:
//! that happens on other threads (see [`super::preparing`]), and debug
//! builds panic when it doesn't.
//!
//! The lock comes before the frame's own lock, and nothing that holds the
//! frame's lock takes another.

use std::{
    collections::BTreeMap,
    ops::Range,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak, mpsc::Receiver},
    time::Duration,
};

use plugin_host::{
    EntryChange, Event, Grant, KernelEvent, NoSlowWork, ObjectTypes, View, VirtualRow,
};

use super::{
    InstallWait, Opening, PluginDownloads, PluginFrame, PluginInstall, PluginRow, Plugins,
};
use crate::{AppError, EntryMove, GlobalShortcut, Workspace, session::WindowKey};

/// Something you ask of an installed plugin from Settings > Plugins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginAction {
    /// Turn it on or off in the open workspace: its manifest's enabled
    /// plugins list changes, then a plugin installed and approved here
    /// runs or stops.
    SetEnabled(bool),
    /// Download it to this device and turn it on in the open workspace, for
    /// a plugin Noura makes that isn't inside the app. Tries again a
    /// download that failed. The workspace remembers the choice until the
    /// download is in.
    Add,
    /// Remove it from this device: its code, its compiled code and your
    /// approvals. Workspace files stay as they are, the manifest's enabled
    /// plugins list included, for your other devices.
    Uninstall,
    /// Approve what a new build adds, and run that build once it is in
    /// place.
    ApproveUpdate,
    /// Keep running the installed build and drop the new build that waits
    /// for approval.
    DeclineUpdate,
    /// Check GitHub for a release newer than the one installed. Its row
    /// says how the check went; a newer release waits there until you
    /// install or decline it.
    CheckForUpdate,
    /// Take this away from it: a capability, a network host or a command
    /// target. Its next call that needs it fails, and what it registered
    /// under a revoked capability goes.
    Revoke(Grant),
    /// Give it back something it declares that you revoked.
    Allow(Grant),
    /// Start it again after it failed too often. The workspace's enabled
    /// plugins list stays as it is.
    Restart,
}

/// Where a plugin to install comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginSource {
    /// A plugin folder, which Noura watches for new builds.
    Folder(PathBuf),
    /// A release archive file, as `noura-plugin package` writes it. Noura
    /// compiles the component itself and never reads the archive again.
    Archive(PathBuf),
    /// The address of a release on GitHub.
    Release(String),
}

/// A place a running plugin drew a view in, by the IDs the kernel gives it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ViewAt<'a> {
    /// The rail page with this ID.
    Page(&'a str),
    /// The sidebar section of the rail page with this ID.
    Sidebar(&'a str),
    /// A plugin's page in Settings, by its section ID.
    Settings(&'a str),
    /// A plugin's Inbox section.
    Inbox { plugin: &'a str, section: &'a str },
    /// The properties panel of an object of a plugin's type.
    Panel {
        object_type: &'a str,
        object_id: &'a str,
    },
}

/// Something you did that a running plugin hears of on its own thread.
pub(crate) enum PluginInput<'a> {
    /// `event` in the view at `at`, in the window `window`. An input value
    /// of the wrong form, such as a date that isn't `YYYY-MM-DD`, never
    /// reaches the plugin, nor does text typed `over` one that changed
    /// since.
    Event {
        at: ViewAt<'a>,
        event: &'a Event,
        over: Option<&'a str>,
        window: WindowKey,
    },
    /// An entry you moved in a calendar grid of the rail page `page`, in the
    /// window `window`.
    EntryMoved {
        page: &'a str,
        moved: EntryMove,
        change: EntryChange,
        window: WindowKey,
    },
    /// The palette command `id`, run in the window `window`.
    Command { id: &'a str, window: WindowKey },
    /// A kernel event for the plugin `plugin`, or for every running plugin
    /// that holds its capability when `plugin` is empty.
    Kernel { plugin: &'a str, event: KernelEvent },
}

/// The shortcuts of the plugins installed here.
pub(crate) struct Shortcuts {
    /// The ones the running plugins declare and you approved, with the
    /// keys they answer to now.
    pub(crate) running: Vec<GlobalShortcut>,
    /// The ones of the plugins installed here that are off in the open
    /// workspace, with the keys you gave each: what turning the plugin on
    /// would register.
    pub(crate) idle: Vec<GlobalShortcut>,
    /// The name people see of each plugin above, by ID.
    pub(crate) names: BTreeMap<String, String>,
}

impl Shortcuts {
    /// The name people see of the plugin `id`.
    pub(crate) fn name(&self, id: &str) -> String {
        self.names.get(id).cloned().unwrap_or_else(|| id.to_owned())
    }
}

/// The plugins service every window shares, or the one an AI tool outside
/// Noura runs.
#[derive(Clone)]
pub(crate) struct PluginService {
    plugins: Arc<Mutex<Plugins>>,
    frame: Arc<Mutex<Arc<PluginFrame>>>,
}

#[derive(Clone)]
pub(crate) struct WeakPluginService {
    plugins: Weak<Mutex<Plugins>>,
    frame: Weak<Mutex<Arc<PluginFrame>>>,
}

impl WeakPluginService {
    pub(crate) fn upgrade(&self) -> Option<PluginService> {
        Some(PluginService {
            plugins: self.plugins.upgrade()?,
            frame: self.frame.upgrade()?,
        })
    }
}

impl PluginService {
    pub(crate) fn new(plugins: Plugins) -> Self {
        let frame = Arc::new(plugins.frame());
        Self {
            plugins: Arc::new(Mutex::new(plugins)),
            frame: Arc::new(Mutex::new(frame)),
        }
    }

    pub(crate) fn downgrade(&self) -> WeakPluginService {
        WeakPluginService {
            plugins: Arc::downgrade(&self.plugins),
            frame: Arc::downgrade(&self.frame),
        }
    }

    /// Run `operation` under the lock, and make a new frame when it
    /// changed what the plugins show.
    pub(super) fn with<R>(&self, operation: impl FnOnce(&mut Plugins) -> R) -> R {
        let mut plugins = lock(&self.plugins);
        let _quick = NoSlowWork::new();
        let result = operation(&mut plugins);
        let stamp = plugins.stamp();
        let mut frame = lock(&self.frame);
        if frame.stamp() != stamp {
            *frame = Arc::new(plugins.frame());
        }
        result
    }

    /// What the running plugins show, as of the last change.
    pub(crate) fn frame(&self) -> Arc<PluginFrame> {
        lock(&self.frame).clone()
    }

    /// The rows of the Plugins page: every plugin installed here or
    /// enabled in the open workspace, by ID. They read the workspace's
    /// manifest now, so they show an outside edit of its enabled list.
    pub(crate) fn rows(&self) -> Vec<PluginRow> {
        self.with(Plugins::rows)
    }

    /// Draw the rail page `page_id`, which shows, again when the time it
    /// asked for came. Returns how long until then, or none when it asked
    /// for none or draws now.
    pub(crate) fn page_redraw(&self, page_id: &str) -> Option<Duration> {
        self.with(|plugins| plugins.page_redraw(page_id))
    }

    /// The file the text of the node `node`, drawn at `at`, comes from, as
    /// its plugin said.
    pub(crate) fn link_source(&self, at: ViewAt<'_>, node: &str) -> Option<String> {
        self.with(|plugins| plugins.link_source(at, node))
    }

    /// Whether the link `url` in the view at `at` shows its whole address
    /// before it opens.
    pub(crate) fn link_asks(&self, at: ViewAt<'_>, url: &str) -> bool {
        self.with(|plugins| plugins.link_asks(at, url))
    }

    /// The shortcuts of the plugins installed here. They read the
    /// workspace's manifest and the keys you gave each now.
    pub(crate) fn shortcuts(&self) -> Shortcuts {
        self.with(|plugins| plugins.shortcuts())
    }

    /// The object types running plugins hold, with their schemas, and the
    /// name people see of each plugin that holds one, by plugin ID.
    pub(crate) fn type_owners(&self) -> (ObjectTypes, BTreeMap<String, String>) {
        self.with(|plugins| plugins.type_owners())
    }

    /// The rows in `range` of the virtual list `node` in the plugin page
    /// `page_id`, each `None` until the plugin returns it. The plugin
    /// fetches the rows it hasn't returned yet on its own thread.
    pub(crate) fn virtual_rows(
        &self,
        page_id: &str,
        node: &str,
        range: Range<u32>,
    ) -> Result<Vec<Option<VirtualRow>>, String> {
        self.with(|plugins| plugins.virtual_rows(page_id, node, range))
    }

    /// The properties panel of the object `object_id` of type
    /// `object_type`, whose file has the revision `revision`, as the
    /// running plugin that holds the type draws it. `None` when no running
    /// plugin holds the type or it has nothing to show. Until the plugin
    /// answers, the panel it drew last shows.
    pub(crate) fn panel(&self, object_type: &str, object_id: &str, revision: &str) -> Option<View> {
        self.with(|plugins| plugins.panel(object_type, object_id, revision))
    }

    /// Do `action` to the plugin `id`.
    pub(crate) fn act(&self, id: &str, action: &PluginAction) -> Result<(), AppError> {
        self.with(|plugins| match action {
            PluginAction::SetEnabled(enabled) => plugins.set_enabled(id, *enabled),
            PluginAction::Add => plugins.add(id),
            PluginAction::Uninstall => plugins.uninstall(id),
            PluginAction::ApproveUpdate => plugins.approve_update(id),
            PluginAction::DeclineUpdate => plugins.decline_update(id),
            PluginAction::CheckForUpdate => plugins.check_update(id),
            PluginAction::Revoke(grant) => plugins.revoke(id, grant),
            PluginAction::Allow(grant) => plugins.allow(id, grant),
            PluginAction::Restart => plugins.restart(id),
        })
    }

    /// Read the plugin at `source` for the install dialog, without running
    /// any of its code. It downloads, reads and compiles on a thread of its
    /// own: the receiver gets the dialog to show once that is done.
    pub(crate) fn review(
        &self,
        source: &PluginSource,
    ) -> (PluginInstall, Option<Receiver<PluginInstall>>) {
        self.with(|plugins| match source {
            PluginSource::Folder(folder) => plugins.review(folder),
            PluginSource::Archive(archive) => plugins.review_archive(archive),
            PluginSource::Release(address) => plugins.review_release(address),
        })
    }

    /// Install the plugin the dialog shows, approving every capability it
    /// lists. What it returns says when the plugin is in place, and
    /// dropping it before then installs nothing.
    pub(crate) fn install(&self, install: &PluginInstall) -> Result<InstallWait, AppError> {
        self.with(|plugins| plugins.install(install))
    }

    /// Take the plugins Noura makes that aren't inside the app from
    /// `downloads`.
    pub(crate) fn set_downloads(&self, downloads: PluginDownloads) {
        self.with(|plugins| plugins.set_downloads(downloads));
    }

    /// Download the plugins `ids` that you chose for a new workspace, also
    /// those you had removed from this device.
    pub(crate) fn chose(&self, ids: &[String]) {
        if let Err(error) = self.with(|plugins| plugins.chose(ids)) {
            tracing::warn!(code = %error.code, "a removed plugin wasn't chosen again");
        }
    }

    /// The names of the chosen or missing plugins that didn't arrive, once.
    pub(crate) fn take_missed(&self) -> Vec<String> {
        self.with(|plugins| plugins.take_missed())
    }

    /// Download the plugins the open workspace uses for `version` of
    /// Noura, before it takes this one's place. The lock is free while
    /// they download.
    pub(crate) fn download_for_update(&self, version: &str) {
        let files = self.with(|plugins| plugins.files_for_update(version));
        if let Some(files) = files {
            files.get();
        }
    }

    /// Install and keep current the plugins in `folder`, the ones inside
    /// the app, and watch them for new builds when `watch` is on.
    pub(crate) fn install_shipped(&self, folder: &Path, watch: bool) {
        self.with(|plugins| plugins.set_shipped(folder, watch));
    }

    /// Whether Noura makes the plugin `id` and installed the build that
    /// runs.
    pub(crate) fn is_noura_made(&self, id: &str) -> bool {
        self.with(|plugins| plugins.is_noura_made(id))
    }

    /// Run the plugins `workspace` enables that this device installed and
    /// approved, after stopping the ones another workspace ran.
    pub(crate) fn open_workspace(&self, workspace: Option<Arc<Workspace>>) {
        self.with(|plugins| plugins.open_workspace(workspace));
    }

    /// Hold the plugin of the rail page `page_id` before its next job, or
    /// let it go on.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn pause(&self, page_id: &str, paused: bool) {
        self.with(|plugins| plugins.pause(page_id, paused));
    }

    /// The work the plugin of the rail page `page_id` did.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn work(&self, page_id: &str) -> super::PluginWork {
        self.with(|plugins| plugins.work(page_id))
    }

    /// The files changed, as the listing `listing` shows: each running
    /// plugin draws again, once per listing, but not the pages nobody
    /// looks at.
    pub(crate) fn files_changed(&self, listing: u64) {
        self.with(|plugins| plugins.files_changed(listing));
    }

    /// Re-register and redraw running plugins after the display language
    /// changed.
    pub(crate) fn locale_changed(&self) {
        self.with(|plugins| plugins.locale_changed());
    }

    /// Hand a running plugin `input`. Returns whether a running plugin
    /// took it: for a command, whether one offers it.
    pub(crate) fn send(&self, input: PluginInput<'_>) -> bool {
        self.with(|plugins| match input {
            PluginInput::Event {
                at,
                event,
                over,
                window,
            } => plugins.event(at, event, over, window),
            PluginInput::EntryMoved {
                page,
                moved,
                change,
                window,
            } => plugins.move_entry(page, moved, change, window),
            PluginInput::Command { id, window } => plugins.run_command(id, window),
            PluginInput::Kernel { plugin, event } => plugins.kernel_event(plugin, event),
        })
    }

    /// Have the window `window` show `opening` when it polls next.
    pub(crate) fn tell(&self, window: WindowKey, opening: Opening) {
        self.with(|plugins| plugins.tell(window, opening));
    }

    /// What the plugin that draws the view at `at` has been sent until now,
    /// to wait for its answers with [`Self::has_answered`].
    pub(crate) fn asked(&self, at: ViewAt<'_>) -> Option<super::Asked> {
        self.with(|plugins| plugins.asked(at))
    }

    /// Whether the plugin did what it was `asked`, or stopped meanwhile.
    pub(crate) fn has_answered(&self, asked: &super::Asked) -> bool {
        self.with(|plugins| plugins.has_answered(asked))
    }

    /// Take new builds, finished checks and the running plugins' answers,
    /// and hand them the kernel's queued events. Returns the frame that
    /// shows it, and what running plugins asked the window `window` to
    /// show, oldest first.
    pub(crate) fn poll(&self, window: Option<WindowKey>) -> (Arc<PluginFrame>, Vec<Opening>) {
        let openings = self.with(|plugins| {
            plugins.poll();
            window
                .map(|window| plugins.take_openings(window))
                .unwrap_or_default()
        });
        (self.frame(), openings)
    }

    /// Note `window` as the one you used last, which takes what kernel
    /// events open.
    pub(crate) fn window_used(&self, window: WindowKey) {
        self.with(|plugins| plugins.window_used(window));
    }

    /// Forget what running plugins asked the window `window` to show, as
    /// when it closes.
    pub(crate) fn window_closed(&self, window: WindowKey) {
        self.with(|plugins| plugins.forget_openings(window));
    }

    /// Call the tool `name` of the running plugin `plugin` with JSON
    /// `arguments`, and wait for its answer. Arguments that don't match
    /// the tool's schema never reach the plugin. The tool runs without the
    /// lock, and the plugin draws again after, which wakes every window.
    pub(crate) fn call_tool(
        &self,
        plugin: &str,
        name: &str,
        arguments: &str,
        key: Option<&str>,
    ) -> Result<String, AppError> {
        let call = self.with(|plugins| plugins.tool_call(plugin, name, arguments, key))?;
        let answer = call.run();
        let wake = self.with(|plugins| {
            plugins.redraw(call.plugin_id());
            plugins.wake.clone()
        });
        // Woken windows call back into the service, so they wake once its
        // lock is free.
        if let Some(wake) = wake {
            wake();
        }
        answer
    }

    /// Call a tool for an AI tool outside Noura, once the plugin is still
    /// on in the workspace's manifest and still holds the `tools`
    /// capability on this device. The tool runs without the lock.
    pub(crate) fn agent_call_tool(
        &self,
        plugin: &str,
        name: &str,
        arguments: &str,
    ) -> Result<String, AppError> {
        let call = self.with(|plugins| plugins.agent_tool_call(plugin, name, arguments))?;
        call.run()
    }

    /// Hold back what finished loading, compiling and installing until the
    /// answer drops.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn hold_prepared(&self) -> super::HeldPlugins {
        self.with(|plugins| plugins.preparing.gate.hold())
    }

    /// Send release downloads through `transport` in place of the
    /// network, as tests do with a stand-in for GitHub.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_release_transport(&self, transport: Arc<dyn local_core::WebTransport>) {
        self.with(|plugins| plugins.set_release_transport(transport));
    }
}

pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

//! The plugins service: installs plugins from folders and from releases
//! on GitHub once you approve their capabilities, keeps those approvals in
//! this device's app data, turns plugins on and off in the open
//! workspace's manifest, runs the ones that are on, reloads a plugin when
//! a new build lands in its folder, and checks GitHub for a newer release
//! when you ask.
//!
//! Every window shares one service. Installing a plugin from a folder is
//! Noura's dev mode: the folder stays where it is, and the service copies
//! each build into the plugin host's library, which compiles it on this
//! device. A release on GitHub downloads on a thread of its own, and its
//! archive goes through the same library. A newer release always waits
//! for you, and one that asks for more lists what it adds, such as a tool
//! that would run without asking. Approvals never come from workspace
//! files, so a workspace that lists a plugin as enabled runs none of its
//! code on a device where you haven't installed and approved it. The
//! plugins that Noura makes are the exception: they come inside the signed
//! app, or match the hashes it carries (see [`downloads`]), so they install
//! approved, and each new build of Noura updates them with what it adds
//! approved.
//!
//! Each running plugin's calls run on a thread of its own, so a plugin that
//! loops, allocates past its memory cap or crashes never holds up a
//! window: its views, commands, Inbox sections, Settings page and tools
//! update when its answers arrive, through [`Plugins::poll`].
//! Loading, compiling and writing a build run on threads of their own too
//! (see [`preparing`]), and `poll` only swaps in what they finished.
//!
//! [`PluginService`] is the interface the rest of Noura calls: it holds the
//! service behind its lock, takes the lock for one operation at a time,
//! and keeps the [`PluginFrame`] windows draw from.

mod built;
mod concern;
pub(crate) mod config;
mod downloads;
mod frame;
mod legacy;
mod names;
pub(crate) mod navigation;
mod preparing;
mod reader;
mod reload;
mod service;
mod shown;
mod ticks;
mod trial;
mod worker;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    ops::Range,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use local_core::HostRequests;
use plugin_host::{
    Archive, Candidate, Capability, DeviceClock, DeviceLocale, EntryChange, Event, Grant,
    InstallError, LoadedPlugin, Navigation, ObjectTypes, PageIcon, PluginHost, PluginManifest,
    ReleaseUrl, Releases, Router, RunningPlugin, Services, Staged, Surface, Value, View, ViewError,
    ViewKind, ViewNode, VirtualRow, WorkspaceObjects, WorkspaceReads, check_rows,
};
use serde::{Deserialize, Serialize};

use crate::{
    AppError, EntryMove, Workspace, ai::Ai, i18n::Lang, plugin_objects::ObjectStore,
    session::WindowKey, store::JsonStore,
};
pub(crate) use built::{Access, BuildGrant, BuildsToUndo, Installing, NotInstalled};
pub use downloads::{
    DOWNLOADED_PLUGINS, DownloadProblem, PluginDownload, PluginDownloads, check_downloaded_plugins,
};
use downloads::{Downloading, is_downloaded};
pub use frame::PluginFrame;
use navigation::{LinkSources, Navigator, Openings};
pub(crate) use navigation::{Opening, Stayed, SystemClock, SystemLocale};
#[cfg(feature = "test-hooks")]
pub use preparing::HeldPlugins;
pub(crate) use preparing::InstallWait;
use preparing::Preparing;
use reload::{Reload, Watcher};
pub use service::{PluginAction, PluginSource};
pub(crate) use service::{PluginInput, PluginService, Shortcuts, ViewAt, WeakPluginService};
use shown::Shown;
pub(crate) use ticks::{NotUndone, Ticks, Written, can_undo, joined, undo};
pub(crate) use trial::{Action, MOST_ACTIONS, Tried};
use worker::{
    Doing, Job, NEEDS_NEWER_NOURA, Outcome, Registrations, RowsFetched, ToolEntry, Worker,
};

/// Where the plugin host keeps installed plugins and their compiled code,
/// under the app data folder.
const LIBRARY: &str = "plugins/library";

/// This device's install records and approvals, under the app data folder.
const RECORDS: &str = "plugins/installed.json";

/// Rail pages that plugins add have IDs that start with this, then the
/// plugin's ID and the page's own ID.
const PAGE_PREFIX: &str = "plugin:";

/// The IDs of plugins' pages in Settings start with this, then the
/// plugin's ID.
pub(crate) const SETTINGS_PREFIX: &str = "plugin-settings:";

/// The IDs of plugins' commands in the command palette start with this,
/// then the plugin's ID and the command's own ID.
pub(crate) const COMMAND_PREFIX: &str = "plugin-command:";

/// How many rows of a virtual list Noura asks a plugin for at once. Each
/// batch starts at a multiple of this.
const ROW_BATCH: u32 = 64;

/// A capability, or one host or target of one, as Settings and the install
/// dialog show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityLine {
    /// The name the manifest uses, such as `workspace-read`.
    pub name: String,
    /// What approving it lets the plugin do.
    pub description: String,
    /// What revoking or allowing this line changes.
    pub grant: Grant,
}

/// The lines for `capabilities`: one per capability, and one per network
/// host, command target and read-only tool.
pub(crate) fn lines(capabilities: &[Capability]) -> Vec<CapabilityLine> {
    capabilities
        .iter()
        .flat_map(|capability| {
            capability
                .grants()
                .into_iter()
                .map(|(grant, description)| CapabilityLine {
                    name: capability.name().to_owned(),
                    description,
                    grant,
                })
        })
        .collect()
}

/// The lines of `capabilities` that `known` doesn't grant: whole
/// capabilities, network hosts, command targets and read-only tools.
fn lines_beyond(capabilities: &[Capability], known: &[Capability]) -> Vec<CapabilityLine> {
    let known: Vec<Grant> = lines(known).into_iter().map(|line| line.grant).collect();
    lines(capabilities)
        .into_iter()
        .filter(|line| !known.contains(&line.grant))
        .collect()
}

/// A plugin as the Plugins page lists it: installed on this device,
/// enabled in the open workspace, or both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRow {
    pub id: String,
    /// The manifest's name, or the ID when it isn't installed here.
    pub name: String,
    pub version: Option<String>,
    /// The icon its manifest names.
    pub icon: Option<PageIcon>,
    /// The folder it was installed from.
    pub folder: Option<String>,
    /// The platforms its manifest declares, in canonical order (`Desktop`,
    /// `Mobile`, `Web`), or empty when no manifest is available locally.
    pub platforms: Vec<plugin_host::Platform>,
    /// What it may use on this device: each capability, network host,
    /// command target and read-only tool it declares that you approved.
    pub approved: Vec<CapabilityLine>,
    /// What it declares that you revoked, which you can allow again.
    pub revoked: Vec<CapabilityLine>,
    /// Whether it is installed on this device.
    pub installed: bool,
    /// Whether Noura makes it: it comes inside the app, or downloads from
    /// Noura's own release.
    pub shipped: bool,
    /// Where its download stands, for one Noura makes that isn't inside
    /// the app. Such a plugin has a row whether it's installed or not.
    pub download: Option<PluginDownload>,
    /// Whether Noura's AI built and installed it here.
    pub built_by_ai: bool,
    /// Whether the open workspace's manifest lists it as enabled.
    pub enabled: bool,
    pub running: bool,
    /// Noura is installing it, updating it or compiling it to start.
    pub preparing: bool,
    /// It failed too often and stopped for this session. Starting it
    /// again leaves the workspace's enabled plugins list as it is. False
    /// for one that needs a newer version of Noura, which another start
    /// doesn't help.
    pub failed: bool,
    /// True when the plugin stopped because it requires a newer version of
    /// Noura, so retrying won't help.
    pub needs_newer_noura: bool,
    /// Why it isn't running or its last reload failed.
    pub problem: Option<String>,
    /// What a new build adds, which waits for your approval before the
    /// build runs. Empty when no build waits, or when the waiting build
    /// adds nothing.
    pub update: Vec<CapabilityLine>,
    /// The release page on GitHub it was installed from.
    pub release: Option<String>,
    /// The version of a new build that waits for you to install it.
    pub newer: Option<String>,
    /// Where checking GitHub for a newer release stands.
    pub update_check: Option<UpdateCheck>,
}

impl PluginRow {
    /// Whether it declares the `ai` capability, so it asks the AI
    /// providers and its page in Plugins holds their settings.
    pub fn uses_ai(&self) -> bool {
        self.approved
            .iter()
            .chain(&self.revoked)
            .any(|line| line.name == "ai")
    }

    /// Whether it declares the `speech` capability, so its page in Plugins
    /// holds the Speech models and shortcuts settings.
    pub fn uses_speech(&self) -> bool {
        self.approved
            .iter()
            .chain(&self.revoked)
            .any(|line| line.name == "speech")
    }

    /// Whether its manifest lists `platform`.
    pub fn supports_platform(&self, platform: plugin_host::Platform) -> bool {
        self.platforms.contains(&platform)
    }

    /// Whether its manifest lists only desktop.
    pub fn is_desktop_only(&self) -> bool {
        !self.platforms.is_empty()
            && self
                .platforms
                .iter()
                .all(|platform| *platform == plugin_host::Platform::Desktop)
    }
}

/// Where checking GitHub for a newer release of a plugin stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheck {
    /// Noura is downloading the newest release.
    Checking,
    /// No release is newer than the installed version, given here.
    Newest(String),
    /// The check failed, for this reason. The installed version stays.
    Failed(String),
}

/// The install dialog: a plugin folder or a release on GitHub, read and
/// compiled but not run, with the capabilities it asks for, or why Noura
/// won't install it.
#[derive(Clone)]
pub struct PluginInstall {
    /// The folder you chose, or the release's page on GitHub.
    pub source: String,
    /// It comes from a release on GitHub, a source nobody reviewed.
    pub from_github: bool,
    /// Noura is still downloading or reading it. Nothing else is known
    /// yet.
    pub reading: bool,
    /// You approved it, and Noura is installing it.
    pub installing: bool,
    pub id: String,
    pub name: String,
    pub version: String,
    pub platforms: Vec<plugin_host::Platform>,
    /// Every capability, network host, command target and read-only tool
    /// the manifest declares, in its order.
    pub capabilities: Vec<CapabilityLine>,
    /// Why the plugin can't be installed. Nothing installs while it is
    /// set.
    pub problem: Option<String>,
    candidate: Option<Candidate>,
}

impl PluginInstall {
    /// A dialog that says why Noura won't install from `source`.
    fn refused(source: String, from_github: bool, problem: String) -> Self {
        Self {
            source,
            from_github,
            reading: false,
            installing: false,
            id: String::new(),
            name: String::new(),
            version: String::new(),
            platforms: Vec::new(),
            capabilities: Vec::new(),
            problem: Some(problem),
            candidate: None,
        }
    }

    /// A dialog for `source` while Noura downloads or reads it.
    fn waiting(source: String, from_github: bool) -> Self {
        Self {
            reading: true,
            problem: None,
            ..Self::refused(source, from_github, String::new())
        }
    }

    /// The dialog once downloading or reading it stopped without an answer.
    pub(crate) fn stopped(self) -> Self {
        let problem = if self.from_github {
            "The download stopped before it finished. Try again."
        } else {
            "Noura couldn't read the plugin. Try again."
        };
        Self::refused(self.source, self.from_github, problem.to_owned())
    }

    /// A dialog that shows what `candidate`, from `source`, asks for.
    fn ready(source: String, from_github: bool, candidate: Candidate, locale: &str) -> Self {
        let manifest = candidate.manifest();
        Self {
            source,
            from_github,
            reading: false,
            installing: false,
            id: manifest.id.clone(),
            name: manifest.localized_name(locale).to_owned(),
            version: manifest.version.to_string(),
            platforms: canonical_platforms(&manifest.platforms),
            capabilities: lines(&manifest.capabilities),
            problem: None,
            candidate: Some(candidate),
        }
    }
}

impl std::fmt::Debug for PluginInstall {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PluginInstall")
            .field("source", &self.source)
            .field("reading", &self.reading)
            .field("id", &self.id)
            .field("capabilities", &self.capabilities)
            .field("problem", &self.problem)
            .finish_non_exhaustive()
    }
}

/// The plugins inside every package of Noura: each one's ID, which names
/// its folder, and its name. [`DOWNLOADED_PLUGINS`] are the others Noura
/// makes.
pub const SHIPPED_PLUGINS: [(&str, &str); 2] = [("calendar", "Calendar"), ("tasks", "Tasks")];

/// The ID and name of every plugin Noura makes, inside the app or not.
pub fn noura_plugins() -> impl Iterator<Item = (&'static str, &'static str)> {
    SHIPPED_PLUGINS.into_iter().chain(DOWNLOADED_PLUGINS)
}

const DESKTOP_AND_MOBILE: &[plugin_host::Platform] = &[
    plugin_host::Platform::Desktop,
    plugin_host::Platform::Mobile,
];
const DESKTOP_ONLY: &[plugin_host::Platform] = &[plugin_host::Platform::Desktop];

/// The platforms declared by the shipped plugin `id`, or empty for unknown
/// plugins.
pub fn shipped_plugin_platforms(id: &str) -> &'static [plugin_host::Platform] {
    match id {
        "chat" | "orbs" | "calendar" | "projects" | "tasks" => DESKTOP_AND_MOBILE,
        "dictation" | "graph" | "transcription" => DESKTOP_ONLY,
        _ => &[],
    }
}

/// Deduplicate and order platforms canonically (`Desktop`, `Mobile`, `Web`).
fn canonical_platforms(platforms: &[plugin_host::Platform]) -> Vec<plugin_host::Platform> {
    let mut ordered: Vec<plugin_host::Platform> = platforms.to_vec();
    ordered.sort();
    ordered.dedup();
    ordered
}

/// A plugin a package should ship and can't, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShippedProblem {
    pub name: &'static str,
    pub reason: String,
}

/// Whether `folder`, a package's plugins folder if it has one, holds every
/// plugin in [`SHIPPED_PLUGINS`] in a form Noura installs and runs: the
/// right manifest, a component that compiles, and a start in a store with
/// no capabilities, which runs the code Wasmtime compiled from it. Nothing
/// is written, and no export runs. Returns one problem per plugin that
/// fails.
pub fn check_shipped_plugins(folder: Option<&Path>) -> Vec<ShippedProblem> {
    let problems = |reason: &str| {
        SHIPPED_PLUGINS
            .iter()
            .map(|&(_, name)| ShippedProblem {
                name,
                reason: reason.to_owned(),
            })
            .collect()
    };
    let Some(folder) = folder else {
        return problems("this copy has no plugins folder");
    };
    // No plugin is installed in a library that doesn't exist, so a
    // reviewed plugin still gets compiled here.
    let host = match PluginHost::shared(folder.join(".no-library")) {
        Ok(host) => host,
        Err(error) => return problems(&error.message),
    };
    SHIPPED_PLUGINS
        .iter()
        .filter_map(|&(id, name)| {
            let reason = match host.inspect(&folder.join(id)) {
                Ok(candidate) if candidate.manifest().id != id => {
                    format!("its folder holds {}", candidate.manifest().id)
                }
                Ok(candidate) => match host.try_start(&candidate) {
                    Ok(()) => return None,
                    Err(error) => error.to_string(),
                },
                Err(error) => error.message,
            };
            Some(ShippedProblem { name, reason })
        })
        .collect()
}

/// The ID and folder of each plugin in `folder`, the plugins inside the app,
/// by ID. Only their manifests are read.
fn shipped_folders(folder: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.join(plugin_host::MANIFEST_FILE).is_file())
        .filter_map(|path| match plugin_host::read_manifest(&path) {
            Ok(manifest) => Some((manifest.id, path)),
            Err(error) => {
                tracing::warn!(
                    code = error.code.as_str(),
                    "a plugin shipping with Noura can't be read"
                );
                None
            }
        })
        .collect();
    found.sort();
    found
}

/// A tool a running plugin offers to AI assistants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginTool {
    pub plugin_id: String,
    pub name: String,
    pub description: String,
    /// The JSON Schema, as JSON text, that the tool's arguments match.
    pub input_schema: String,
    /// Its plugin's manifest says it only reads the workspace and you
    /// approved that, so a chat never asks before it runs. Any other tool
    /// may change the workspace.
    pub read_only: bool,
    /// What the tool says it does beyond answering, which decides when a
    /// run asks before it calls the tool, or none when it doesn't say.
    pub effect: Option<plugin_host::ToolEffect>,
    /// Whether the tool performs its effect once per idempotency key.
    pub idempotency: Option<plugin_host::ToolIdempotency>,
    /// What a run step reads while the tool runs and once it finished,
    /// and what an approval asks with, from the plugin's manifest.
    pub words: Option<plugin_host::ToolWord>,
    /// The hosts its plugin's network capability declares, so a call with
    /// workspace text in its arguments asks after untrusted content.
    pub network_hosts: Vec<String>,
}

/// What a plugin view shows: the view, or why it can't be drawn.
pub type PluginView = Result<View, String>;

/// A running plugin's Inbox section.
#[derive(Clone)]
pub(crate) struct PluginSection {
    pub(crate) plugin_id: String,
    pub(crate) section_id: String,
    pub(crate) title: String,
    /// The plugin's first rail page, whose place the section takes among
    /// the Inbox's sections.
    pub(crate) page_id: Option<String>,
    /// The view, shared with the frame it came from.
    pub(crate) content: Arc<PluginView>,
}

/// This device's record of an installed plugin.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Record {
    /// The folder it was installed from, which Noura watches for new
    /// builds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder: Option<String>,
    /// The page of the release on GitHub it was installed from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    release: Option<String>,
    /// What you approved. A plugin may use what it declares and this
    /// holds.
    approved: Vec<Capability>,
    /// Noura makes it, and installed it approved.
    #[serde(default)]
    shipped: bool,
    /// The SHA-256 of the release archive it came from, for one Noura
    /// downloaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    archive: Option<String>,
    /// Noura's AI built and installed it: what each install granted, and
    /// how.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    built_by_ai: Option<built::AiBuilt>,
}

impl Record {
    /// Whether it runs in dev mode: someone installed it from a folder,
    /// rather than Noura or its AI.
    fn is_dev(&self) -> bool {
        self.folder.is_some() && !self.shipped && self.built_by_ai.is_none()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Records {
    #[serde(default)]
    plugins: BTreeMap<String, Record>,
    /// The plugins Noura makes that this device installed once. One you
    /// uninstalled stays uninstalled, until you add it again.
    #[serde(default)]
    shipped_reviewed: BTreeSet<String>,
    /// The plugins the AI built and you removed. Only a run you start
    /// installs one again.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    removed_builds: BTreeSet<String>,
}

/// A properties panel a running plugin drew for one object.
struct Panel {
    /// The panel, or none when there is nothing to show.
    view: Option<View>,
    /// Why it can't show, in dev mode.
    problem: Option<String>,
    /// Why the last press in it failed, in dev mode.
    press_problem: Option<String>,
    drawn: Drawn,
    /// The file revision a draw was asked for that hasn't answered yet.
    requested: Option<String>,
    /// Something changed since that draw started, so its answer may show
    /// what came before and the panel draws again after it.
    outdated: bool,
}

/// Which revision of an object's file a panel shows.
enum Drawn {
    /// None yet, or the plugin did something since that may change it.
    Nothing,
    Revision(String),
    /// The plugin drew it right after handling a press in it, so it shows
    /// the file as the plugin left it: the revision the note reads next.
    AfterPress,
}

impl Panel {
    /// The panel's files may have changed: it draws again the next time it
    /// shows, and a draw on its way counts for nothing.
    fn draw_again(&mut self) {
        self.drawn = Drawn::Nothing;
        self.outdated = self.requested.is_some();
    }

    /// A panel the plugin hasn't drawn yet, which shows nothing.
    fn empty() -> Self {
        Self {
            view: None,
            problem: None,
            press_problem: None,
            drawn: Drawn::Nothing,
            requested: None,
            outdated: false,
        }
    }

    /// Whether the panel shows the object's file at `revision`.
    fn current_for(&mut self, revision: &str) -> bool {
        match &self.drawn {
            Drawn::Nothing => false,
            Drawn::Revision(drawn) => drawn == revision,
            Drawn::AfterPress => {
                self.drawn = Drawn::Revision(revision.to_owned());
                true
            }
        }
    }
}

/// The jobs a plugin had been sent at some point, for
/// [`Plugins::has_answered`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    plugin: String,
    generation: u64,
    sent: usize,
}

/// A running plugin, the thread its calls run on, and what it registered
/// and drew last.
struct Running {
    plugin: Arc<RunningPlugin>,
    /// Which start this is, so an answer from an earlier one is ignored.
    generation: u64,
    jobs: Sender<Job>,
    /// Jobs sent whose answers the service hasn't taken yet.
    outstanding: usize,
    /// Jobs sent since it started, in the order it does them.
    sent: usize,
    redraw_queued: Arc<AtomicBool>,
    files_queued: Arc<AtomicBool>,
    draws_anyway: Arc<AtomicBool>,
    /// Which of its pages are on screen.
    shown: Arc<Shown>,
    /// The files the texts it draws come from.
    link_sources: LinkSources,
    registrations: Registrations,
    /// The views it drew last, which frames share.
    views: BTreeMap<Surface, Arc<PluginView>>,
    /// Why a title it registered shows the plugin's name instead.
    misnamed: Option<String>,
    /// It failed too often and stopped for this session.
    failed: bool,
    /// The last registration refresh aborted before finishing, so the plugin
    /// needs another `Job::Refresh` pass.
    needs_refresh: bool,
    /// Earliest time to auto-retry a failed `Job::Refresh` during `poll()`.
    retry_refresh_at: Option<Instant>,
    /// The properties panels it drew, by object ID.
    panels: BTreeMap<String, Panel>,
    /// The rows of each virtual list fetched since the views were drawn,
    /// by page and node ID.
    rows: HashMap<(String, String), Rows>,
    /// It drew every view at least once.
    drew: bool,
    /// When each page that asked to be drawn again is due.
    due: BTreeMap<String, Due>,
}

/// When a page that asked to be drawn again draws.
struct Due {
    at: Instant,
    /// The page draws again now, so it's asked only once.
    asked: bool,
}

/// The work a plugin did since it started, for tests.
#[cfg(feature = "test-hooks")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginWork {
    /// How many times it drew the page asked about.
    pub draws: u64,
    /// How many times it drew anything after a job.
    pub redraws: u64,
    /// How many times any plugin read the workspace's links.
    pub links_read: u64,
    /// How long its thread worked on changes to the files.
    pub on_changes: Duration,
}

/// The rows of one virtual list fetched so far.
#[derive(Default)]
struct Rows {
    /// Counts the times its page was drawn, so rows fetched for a page
    /// drawn before are dropped.
    drawn: u64,
    /// The start of each batch asked for, whatever came back.
    asked: HashSet<u32>,
    rows: HashMap<u32, VirtualRow>,
    /// The rows fetched before the views were last drawn, which show until
    /// the plugin returns the rows at their places again, so the list
    /// doesn't empty while it does.
    earlier: HashMap<u32, VirtualRow>,
    /// The ID of every row fetched, which no other row may repeat.
    ids: HashSet<String>,
    /// Why the plugin's rows can't be shown.
    problem: Option<String>,
}

impl Rows {
    /// Ask for every row again, as after the page was drawn again.
    fn again(&mut self) {
        self.drawn += 1;
        let fetched = std::mem::take(&mut self.rows);
        self.earlier.extend(fetched);
        self.asked.clear();
        self.ids.clear();
        self.problem = None;
    }

    /// The row at `index`, fetched since the views were drawn or before.
    fn get(&self, index: u32) -> Option<VirtualRow> {
        self.rows
            .get(&index)
            .or_else(|| self.earlier.get(&index))
            .cloned()
    }
}

type Wake = Arc<dyn Fn() + Send + Sync>;

/// A new build of an installed plugin that waits for you: from its folder,
/// when it adds capabilities, or from a newer release on GitHub.
#[derive(Clone)]
struct Offer {
    candidate: Candidate,
    /// The page of the release it comes from, for one from GitHub.
    release: Option<String>,
}

/// What checking GitHub for a newer release of a plugin found.
struct Checked {
    id: String,
    found: Result<Found, InstallError>,
}

enum Found {
    /// No release is newer than the installed version.
    Newest,
    /// This newer release, read and compiled.
    Newer(Box<Offer>),
}

/// A tool call checked against the tool's schema, ready to run off the
/// service's lock.
pub(crate) struct ToolCall {
    plugin: Arc<RunningPlugin>,
    name: String,
    arguments: String,
    key: Option<String>,
}

impl ToolCall {
    /// Run the tool in its plugin and wait for its answer.
    pub(crate) fn run(&self) -> Result<String, AppError> {
        match self
            .plugin
            .call_tool(&self.name, &self.arguments, self.key.as_deref())
        {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(message)) => Err(AppError::new("plugin_tool_failed", message)),
            Err(error) => {
                tracing::warn!(%error, "a plugin tool failed");
                Err(AppError::new(
                    "plugin_failed",
                    worker::failure_message(&error, Doing::Running),
                ))
            }
        }
    }

    pub(crate) fn plugin_id(&self) -> &str {
        self.plugin.id()
    }
}

pub(crate) struct Plugins {
    app_data: PathBuf,
    store: JsonStore<Records>,
    /// What the store holds. Every window shares this service, so only it
    /// writes the store.
    records: Records,
    host: Option<Arc<PluginHost>>,
    /// The installed plugins' manifests, read once rather than per frame.
    manifests: BTreeMap<String, PluginManifest>,
    /// The workspace the running plugins read.
    workspace: Option<Arc<Workspace>>,
    /// The workspace's changes, which say when a plugin's settings file
    /// changed.
    settings_events: Option<tokio::sync::broadcast::Receiver<local_core::CoreEvent>>,
    /// Carries one running plugin's command calls to another.
    router: Arc<Router>,
    /// The plugins whose commands another plugin called, to draw again.
    called: Receiver<String>,
    /// Sends plugins' requests to their declared hosts.
    network: Arc<HostRequests>,
    /// The object types the running plugins registered.
    types: ObjectTypes,
    /// What the plugins write while they answer something you did.
    ticks: Arc<Ticks>,
    /// How many times a running plugin ran code that may have written
    /// files: it handled an event, or ran a command for the palette,
    /// another plugin or a tool. Each window's open notes look at their
    /// files when this changes.
    acts: u64,
    running: BTreeMap<String, Running>,
    generations: u64,
    outcomes: (Sender<Outcome>, Receiver<Outcome>),
    problems: BTreeMap<String, String>,
    /// New builds that wait for you to approve them.
    updates: BTreeMap<String, Offer>,
    /// Downloads plugin releases from GitHub.
    releases: Arc<Releases>,
    /// What each check for a newer release found, as it finishes.
    checks: (Sender<Checked>, Receiver<Checked>),
    /// Where each plugin's last check for a newer release stands.
    update_checks: BTreeMap<String, UpdateCheck>,
    watchers: BTreeMap<String, Watcher>,
    /// Watch the plugins inside the app for new builds too, while someone
    /// develops them.
    watch_shipped: bool,
    reload_sender: Sender<Reload>,
    reloads: Receiver<Reload>,
    /// The listing whose file changes the running plugins drew last.
    listing_drawn: u64,
    /// The clock running plugins read.
    clock: Option<Arc<dyn DeviceClock>>,
    /// The display locale running plugins read.
    locale: Option<Arc<dyn DeviceLocale>>,
    /// What running plugins asked each window to show.
    openings: Openings,
    /// The window you used last, which takes what kernel events open.
    last_window: Option<WindowKey>,
    /// Wakes every window, as a reload watcher does once it read a build.
    wake: Option<Wake>,
    /// Counts the changes the windows show: plugins, pages and views.
    version: u64,
    /// It serves an AI tool outside Noura. The app installs, updates and
    /// removes plugins and watches their folders, so this service leaves
    /// the library and the folders alone.
    agent: bool,
    /// The AI service plugins that hold `ai` chat through.
    ai: Option<Arc<Ai>>,
    /// Speech, shortcuts, paste and the menu bar, for the plugins that
    /// hold them.
    speech: Option<Arc<crate::speech_kernel::SpeechKernel>>,
    /// How many times plugins read the links.
    #[cfg(feature = "test-hooks")]
    links_read: Arc<std::sync::atomic::AtomicU64>,
    /// The downloads of the plugins Noura makes.
    downloading: Downloading,
    /// The plugins that load, compile or install now.
    preparing: Preparing,
    /// The plugins a run is installing now.
    installing: BTreeSet<String>,
    /// How many installs failed in each run, until Noura quits.
    failed_installs: BTreeMap<String, usize>,
    /// Your answers to builds that reach out, until Noura quits.
    yeses: Vec<built::Yes>,
    /// The object types each plugin's build lists, by plugin and the
    /// build's digest.
    listed_types: BTreeMap<String, (String, Vec<String>)>,
}

impl Plugins {
    pub(crate) fn new(app_data: &Path) -> Self {
        let (reload_sender, reloads) = channel();
        // A missing or unreadable store holds no approvals, so no plugin
        // runs until you install it again.
        let store = JsonStore::new(app_data.join(RECORDS), "plugin approvals");
        let mut records = store.load();
        built::adopt_staged(app_data, &mut records);
        // Before 0.8.0 these came inside the app, which the record names as
        // their folder.
        for (id, record) in &mut records.plugins {
            if record.shipped && is_downloaded(id) {
                record.folder = None;
            }
        }
        let router = Arc::new(Router::default());
        let (called_sender, called) = channel();
        router.on_called(Arc::new(move |id: &str| {
            let _ = called_sender.send(id.to_owned());
        }));
        Self {
            app_data: app_data.to_owned(),
            store,
            records,
            host: None,
            manifests: BTreeMap::new(),
            workspace: None,
            settings_events: None,
            router,
            called,
            network: Arc::new(HostRequests::https()),
            types: ObjectTypes::new(),
            ticks: Arc::default(),
            acts: 0,
            running: BTreeMap::new(),
            generations: 0,
            outcomes: channel(),
            problems: BTreeMap::new(),
            updates: BTreeMap::new(),
            releases: Arc::new(Releases::github()),
            checks: channel(),
            update_checks: BTreeMap::new(),
            watchers: BTreeMap::new(),
            watch_shipped: false,
            reload_sender,
            reloads,
            listing_drawn: 0,
            clock: None,
            locale: None,
            openings: Openings::default(),
            last_window: None,
            wake: None,
            version: 0,
            agent: false,
            ai: None,
            speech: None,
            #[cfg(feature = "test-hooks")]
            links_read: Arc::default(),
            downloading: Downloading::default(),
            preparing: Preparing::default(),
            installing: BTreeSet::new(),
            failed_installs: BTreeMap::new(),
            yeses: Vec::new(),
            listed_types: BTreeMap::new(),
        }
    }

    /// The service for an AI tool outside Noura, such as the MCP server,
    /// which runs beside the app on the same app data. It reads this
    /// device's install records and approvals, and never changes the
    /// library or watches plugin folders.
    pub(crate) fn for_agent(app_data: &Path) -> Self {
        Self {
            agent: true,
            ..Self::new(app_data)
        }
    }

    /// Let plugins that hold `ai` chat through `ai`, from the next start
    /// on.
    pub(crate) fn set_ai(&mut self, ai: Arc<Ai>) {
        self.ai = Some(ai);
    }

    /// Serve speech, shortcuts, paste and the menu bar from `speech`,
    /// from the next start on.
    pub(crate) fn set_speech(&mut self, speech: Arc<crate::speech_kernel::SpeechKernel>) {
        self.speech = Some(speech);
    }

    /// The shortcuts the running plugins declare and you approved, then
    /// those of the plugins installed here that are off in the open
    /// workspace, each with the keys it answers to now.
    fn shortcuts(&self) -> Shortcuts {
        let mut shortcuts = Shortcuts {
            running: Vec::new(),
            idle: Vec::new(),
            names: BTreeMap::new(),
        };
        let Some(kernel) = &self.speech else {
            return shortcuts;
        };
        let locale = self.locale_code();
        let declared = |id: &String, record: &Record| {
            crate::speech_kernel::approved_shortcuts(&record.approved)
                .into_iter()
                .map(|shortcut| crate::GlobalShortcut {
                    plugin: id.clone(),
                    keys: kernel
                        .speech
                        .shortcut_keys(id, &shortcut.id, shortcut.keys_here()),
                    declared: shortcut.keys_here().to_owned(),
                    title: self.manifests.get(id).map_or_else(
                        || shortcut.title.clone(),
                        |manifest| {
                            manifest
                                .localized_shortcut_title(&shortcut.id, &shortcut.title, &locale)
                                .to_owned()
                        },
                    ),
                    id: shortcut.id,
                })
                .collect::<Vec<_>>()
        };
        shortcuts.running = self
            .running
            .iter()
            .filter(|(_, running)| !running.failed)
            .filter_map(|(id, _)| Some((id, self.records.plugins.get(id)?)))
            .flat_map(|(id, record)| declared(id, record))
            .collect();
        // The plugins that are off, while a workspace is open.
        if self.workspace.is_some() {
            let enabled = self.enabled();
            shortcuts.idle = self
                .records
                .plugins
                .iter()
                .filter(|(id, _)| !enabled.contains(id))
                .flat_map(|(id, record)| declared(id, record))
                .collect();
        }
        shortcuts.names = shortcuts
            .running
            .iter()
            .chain(&shortcuts.idle)
            .map(|shortcut| (shortcut.plugin.clone(), self.shown_name(&shortcut.plugin)))
            .collect();
        shortcuts
    }

    /// The name of the plugin `id`, localized for the active display locale,
    /// or its ID.
    fn shown_name(&self, id: &str) -> String {
        let locale = self.locale_code();
        self.manifests
            .get(id)
            .map(|manifest| manifest.localized_name(&locale).to_owned())
            .or_else(|| {
                noura_plugins()
                    .find(|(known, _)| *known == id)
                    .map(|(_, name)| Lang::from_tag(&locale).message(name).into_owned())
            })
            .unwrap_or_else(|| id.to_owned())
    }

    /// Whether the running plugin `id` was approved `capability`.
    fn holds(&self, id: &str, capability: &str) -> bool {
        self.running.contains_key(id)
            && self
                .records
                .plugins
                .get(id)
                .is_some_and(|record| Capability::holds(&record.approved, capability))
    }

    /// Hand the kernel event `event` to the plugin `id`, or to every
    /// running plugin that holds its capability when `id` is empty.
    /// Returns whether one took it.
    fn kernel_event(&mut self, id: &str, event: plugin_host::KernelEvent) -> bool {
        use plugin_host::KernelEvent;
        let capability = match &event {
            KernelEvent::ShortcutPressed(_) | KernelEvent::ShortcutReleased(_) => {
                "global-shortcuts"
            }
            KernelEvent::MenuItemChosen(_) => "menu-bar-items",
            KernelEvent::NotificationChosen(_) => "notifications",
            KernelEvent::RunOpened(_) => "ai",
            _ => "speech",
        };
        let targets: Vec<String> = if id.is_empty() {
            match &event {
                KernelEvent::RunOpened(opening) => {
                    let target = if opening.orb == workspace_format::orb::DEFAULT_ORB_ID {
                        crate::ai::orbs::CHAT_PLUGIN
                    } else {
                        crate::ai::orbs::ORBS_PLUGIN
                    };
                    vec![target.to_owned()]
                }
                _ => self.running.keys().cloned().collect(),
            }
        } else {
            vec![id.to_owned()]
        };
        let mut taken = false;
        for target in targets {
            if self.holds(&target, capability) {
                self.acts += 1;
                self.send(&target, Job::Kernel(event.clone()));
                taken = true;
            }
        }
        taken
    }

    pub(crate) fn set_wake(&mut self, wake: Wake) {
        self.wake = Some(wake);
    }

    /// Send release downloads through `transport` in place of the
    /// network, as tests do with a stand-in for GitHub.
    #[cfg(feature = "test-hooks")]
    fn set_release_transport(&mut self, transport: Arc<dyn local_core::WebTransport>) {
        self.releases = Arc::new(Releases::with_transport(transport));
    }

    /// Give the plugins this clock and time zone, from the next start on.
    pub(crate) fn set_clock(&mut self, clock: Arc<dyn DeviceClock>) {
        self.clock = Some(clock);
    }

    /// Give the plugins this display locale, from the next call on.
    pub(crate) fn set_locale(&mut self, locale: Arc<dyn DeviceLocale>) {
        self.locale = Some(locale);
    }

    /// The active BCP 47 locale tag, defaulting to `"en"`.
    pub(crate) fn locale_code(&self) -> String {
        self.locale
            .as_ref()
            .map_or_else(|| "en".to_owned(), |locale| locale.current())
    }

    /// Take what running plugins asked the window `window` to show,
    /// oldest first.
    fn take_openings(&mut self, window: WindowKey) -> Vec<Opening> {
        // The first window to ask, until you use one.
        let last_used = *self.last_window.get_or_insert(window) == window;
        let mut openings = self
            .openings
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let mut taken = Vec::new();
        openings.retain(|(asked, opening)| {
            if *asked == window || (last_used && *asked == WindowKey::LAST_USED) {
                taken.push(opening.clone());
                false
            } else {
                true
            }
        });
        taken
    }

    /// Have the window `window` show `opening`.
    fn tell(&mut self, window: WindowKey, opening: Opening) {
        self.openings
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .push((window, opening));
    }

    /// Forget what running plugins asked the window `window` to show, as
    /// when it closes.
    fn forget_openings(&mut self, window: WindowKey) {
        let mut openings = self
            .openings
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        openings.retain(|(asked, _)| *asked != window);
        drop(openings);
        if self.last_window == Some(window) {
            self.last_window = None;
        }
    }

    /// Note `window` as the one you used last.
    fn window_used(&mut self, window: WindowKey) {
        self.last_window = Some(window);
    }

    /// The object types running plugins hold, with their schemas, and the
    /// name people see of each plugin that holds one, by plugin ID.
    fn type_owners(&self) -> (ObjectTypes, BTreeMap<String, String>) {
        let locale = self.locale_code();
        let names = self
            .types
            .held()
            .into_iter()
            .map(|(_, plugin)| {
                let name = self.manifests.get(&plugin).map_or_else(
                    || plugin.clone(),
                    |manifest| manifest.localized_name(&locale).to_owned(),
                );
                (plugin, name)
            })
            .collect();
        (self.types.clone(), names)
    }

    fn changed(&mut self) {
        self.version += 1;
    }

    /// Whether a running plugin has calls whose answers haven't been
    /// taken yet.
    fn is_working(&self) -> bool {
        self.running.values().any(|running| {
            running.outstanding > 0 || (!running.failed && running.shown.wants_draw())
        })
    }

    /// Hold the plugin of the rail page `page_id` before its next job, or
    /// let it go on.
    #[cfg(feature = "test-hooks")]
    fn pause(&self, page_id: &str, paused: bool) {
        if let Some(running) = split_page_id(page_id).and_then(|(id, _)| self.running.get(id)) {
            running.shown.paused.store(paused, Ordering::SeqCst);
        }
    }

    /// The work the plugin of the rail page `page_id` did.
    #[cfg(feature = "test-hooks")]
    fn work(&self, page_id: &str) -> PluginWork {
        let (draws, redraws, on_changes) = split_page_id(page_id)
            .and_then(|(plugin, page)| Some(self.running.get(plugin)?.shown.draws(page)))
            .unwrap_or_default();
        PluginWork {
            draws,
            redraws,
            links_read: self.links_read.load(Ordering::Relaxed),
            on_changes,
        }
    }

    /// Whether a check for a newer release, a download, a load or an
    /// install runs.
    fn is_checking(&self) -> bool {
        self.downloading.is_running()
            || self.preparing.is_running()
            || self
                .update_checks
                .values()
                .any(|check| *check == UpdateCheck::Checking)
    }

    /// Change the records and save them. Returns the error to show when
    /// they couldn't be saved; the records then stay as they were.
    fn save_records(&mut self, change: impl FnOnce(&mut Records)) -> Result<(), AppError> {
        let mut records = self.records.clone();
        change(&mut records);
        self.store.save(&records).map_err(|error| {
            tracing::warn!(%error, "the plugin approvals weren't saved");
            AppError::new(
                "plugin_approvals_unsaved",
                "Couldn't save the plugin approvals.",
            )
        })?;
        self.records = records;
        Ok(())
    }

    /// The plugin host, started the first time something needs it. Starting
    /// it drops library entries this device has no record of, as after the
    /// records file was lost or couldn't be read: such an entry holds no
    /// approval, and installing the plugin from its folder again needs its
    /// ID free. It also watches the folder of each plugin you installed
    /// from one for new builds. [`Self::set_shipped`] looks after the
    /// plugins inside the app.
    fn host(&mut self) -> Result<Arc<PluginHost>, AppError> {
        if let Some(host) = &self.host {
            return Ok(host.clone());
        }
        let library = self.app_data.join(LIBRARY);
        let host = if self.agent {
            PluginHost::shared(library)
        } else {
            PluginHost::new(library)
        };
        let host = Arc::new(host.map_err(|error| from_install(&error))?);
        self.host = Some(host.clone());
        if !self.agent {
            self.put_back_unproven(&host);
        }
        let records = self.records.plugins.clone();
        if self.agent {
            for id in records.keys() {
                if let Ok((manifest, _)) = host.installed(id) {
                    self.manifests.insert(id.clone(), manifest);
                }
            }
            return Ok(host);
        }
        built::remove_staged(&self.app_data);
        for id in host.installed_ids() {
            if !records.contains_key(&id)
                && let Err(error) = host.uninstall(&id)
            {
                tracing::warn!(
                    code = error.code.as_str(),
                    "a plugin without approvals stayed"
                );
            }
        }
        for (id, record) in records {
            match host.installed(&id) {
                Ok((manifest, digest)) => {
                    self.manifests.insert(id.clone(), manifest);
                    if !record.shipped
                        && let Some(folder) = &record.folder
                    {
                        self.watch(&id, folder, digest);
                    }
                }
                Err(error) => {
                    tracing::warn!(
                        code = error.code.as_str(),
                        "an installed plugin can't be read"
                    );
                    self.problems.insert(id, error.message);
                }
            }
        }
        Ok(host)
    }

    /// The rows of the Plugins page: every plugin installed here, enabled
    /// in the open workspace or made by Noura, by ID.
    fn rows(&mut self) -> Vec<PluginRow> {
        if !self.records.plugins.is_empty()
            && let Err(error) = self.host()
        {
            tracing::warn!(code = %error.code, "the plugin host didn't start");
        }
        let records = &self.records.plugins;
        let enabled = self.enabled();
        let mut ids: Vec<&str> = records
            .keys()
            .chain(&enabled)
            .map(String::as_str)
            .chain(self.downloading.offered())
            .chain(self.preparing.shipped())
            .collect();
        ids.sort();
        ids.dedup();
        ids.into_iter()
            .map(|id| {
                let record = records.get(id);
                let manifest = self.manifests.get(id).filter(|_| record.is_some());
                let (approved, revoked) = match (manifest, record) {
                    (Some(manifest), Some(record)) => {
                        let granted = Capability::granted(&manifest.capabilities, &record.approved);
                        let revoked = lines_beyond(&manifest.capabilities, &granted);
                        (lines(&granted), revoked)
                    }
                    (None, Some(record)) => (lines(&record.approved), Vec::new()),
                    _ => (Vec::new(), Vec::new()),
                };
                let offer = self.updates.get(id).filter(|_| manifest.is_some());
                let update = match (offer, manifest) {
                    (Some(offer), Some(manifest)) => lines_beyond(
                        &offer.candidate.manifest().capabilities,
                        &manifest.capabilities,
                    ),
                    _ => Vec::new(),
                };
                let running = self.running.get(id);
                let platforms = manifest.map_or_else(
                    || shipped_plugin_platforms(id).to_vec(),
                    |manifest| canonical_platforms(&manifest.platforms),
                );
                let download = self.downloading.state(id);
                PluginRow {
                    id: id.to_owned(),
                    name: self.shown_name(id),
                    version: manifest.map(|manifest| manifest.version.to_string()),
                    icon: manifest.and_then(|manifest| manifest.icon),
                    folder: record.and_then(|record| record.folder.clone()),
                    platforms,
                    release: record.and_then(|record| record.release.clone()),
                    newer: offer.map(|offer| offer.candidate.manifest().version.to_string()),
                    update_check: self.update_checks.get(id).cloned(),
                    approved,
                    revoked,
                    installed: record.is_some(),
                    shipped: record.map_or_else(
                        || download.is_some() || self.preparing.shipped().any(|new| new == id),
                        |record| record.shipped,
                    ),
                    // One you installed yourself under the same ID is
                    // yours.
                    download: download.filter(|_| record.is_none_or(|record| record.shipped)),
                    built_by_ai: record.is_some_and(|record| record.built_by_ai.is_some()),
                    enabled: enabled.iter().any(|enabled| enabled == id),
                    running: running.is_some_and(|running| !running.failed),
                    preparing: self.preparing.shows(id),
                    failed: running.is_some_and(|running| {
                        running.failed && !running.plugin.health().needs_newer_noura
                    }),
                    needs_newer_noura: running
                        .is_some_and(|running| running.plugin.health().needs_newer_noura),
                    problem: self
                        .problems
                        .get(id)
                        .cloned()
                        .or_else(|| running.and_then(Running::panel_problem)),
                    update,
                }
            })
            .collect()
    }

    /// The plugin IDs the open workspace's manifest lists as enabled. The
    /// entries that name parts of the kernel, such as `sync`, stay in the
    /// manifest and out of this list.
    fn enabled(&self) -> Vec<String> {
        let mut enabled = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.engine().manifest().enabled_plugins)
            .unwrap_or_default();
        enabled.retain(|id| !workspace_format::is_kernel_module_id(id));
        enabled
    }

    /// Run the plugins `workspace` enables that this device installed and
    /// approved, after stopping the ones another workspace ran, and
    /// download the ones Noura makes that are missing.
    fn open_workspace(&mut self, workspace: Option<Arc<Workspace>>) {
        self.run_enabled(workspace);
        self.get_missing();
    }

    fn run_enabled(&mut self, workspace: Option<Arc<Workspace>>) {
        let ids: Vec<String> = self.running.keys().cloned().collect();
        for id in ids {
            self.stop(&id);
        }
        self.preparing.forget_loads();
        self.settings_events = workspace
            .as_ref()
            .map(|workspace| workspace.engine().subscribe());
        self.workspace = workspace;
        self.listing_drawn = 0;
        self.changed();
        // The app moves settings that Noura 0.4 kept among your files
        // before the plugins that read them start. An AI tool outside
        // Noura leaves them to the app.
        if !self.agent
            && let Some(workspace) = &self.workspace
        {
            let moved = legacy::migrate(workspace, &self.app_data);
            if !moved.is_empty() {
                tracing::info!(
                    ?moved,
                    "moved plugin settings out of the workspace's folders"
                );
            }
        }
        if self.workspace.is_none() || self.records.plugins.is_empty() {
            return;
        }
        if let Err(error) = self.host() {
            tracing::warn!(code = %error.code, "the plugin host didn't start");
            return;
        }
        for id in self.enabled() {
            // AI tools you connect to Noura don't get plugins the AI built.
            if !(self.agent && self.is_built(&id)) {
                self.start(&id);
            }
        }
        self.changed();
    }

    /// Whether Noura's AI built the installed plugin `id`.
    fn is_built(&self, id: &str) -> bool {
        self.records
            .plugins
            .get(id)
            .is_some_and(|record| record.built_by_ai.is_some())
    }

    /// Stop the plugin `id`: its thread ends, other plugins can no longer
    /// call its commands, and what it registered goes.
    fn stop(&mut self, id: &str) {
        self.preparing.forget_load(id);
        if let Some(running) = self.running.remove(id) {
            running.plugin.release_object_types();
        }
        if let Some(speech) = &self.speech {
            speech.forget_plugin(id);
        }
        self.router.remove(id);
    }

    /// Run `loaded`, the installed build of the plugin `id`, with what you
    /// approved, and ask it what it registers. Its code runs on its own
    /// thread. A plugin that was running, as before a reload, keeps
    /// showing what it registered and drew until the new start answers, so
    /// its open pages stay.
    fn run(&mut self, id: &str, loaded: LoadedPlugin) {
        let (registrations, views) = self
            .running
            .get(id)
            .filter(|running| !running.failed)
            .map(|running| (running.registrations.clone(), running.views.clone()))
            .unwrap_or_default();
        self.stop(id);
        self.problems.remove(id);
        let Some(record) = self.records.plugins.get(id).cloned() else {
            return;
        };
        let Some(workspace) = self.workspace.clone() else {
            return;
        };
        let host = match self.host() {
            Ok(host) => host,
            Err(error) => {
                self.problems.insert(id.to_owned(), error.message);
                self.changed();
                return;
            }
        };
        workspace.engine().forget_plugin_reads(id);
        let reader: Arc<dyn WorkspaceReads> = Arc::new(reader::WorkspaceReader(
            workspace.clone(),
            id.to_owned(),
            #[cfg(feature = "test-hooks")]
            self.links_read.clone(),
        ));
        let ticks = self.ticks.clone();
        let objects: Arc<dyn WorkspaceObjects> = Arc::new(
            ObjectStore::new(id, workspace.clone(), self.types.clone())
                .with_locale(self.locale.clone())
                .noting(ticks.clone()),
        );
        let navigator = Arc::new(Navigator::new(id, self.openings.clone()));
        let navigation: Arc<dyn Navigation> = navigator.clone();
        let speech = self.speech.as_ref().map(|kernel| {
            kernel.services(
                id,
                crate::speech_kernel::approved_shortcuts(&record.approved),
                navigator.clone(),
                workspace.clone(),
            )
        });
        let settings = Arc::new(config::PluginSettings::new(
            id,
            workspace.clone(),
            &self.app_data,
        ));
        let services = Services {
            workspace: Some(reader),
            objects: Some(objects),
            types: self.types.clone(),
            only_types: record
                .built_by_ai
                .as_ref()
                .and_then(|built| built.types.clone()),
            network: Some(self.network.clone()),
            router: Arc::downgrade(&self.router),
            clock: self.clock.clone(),
            locale: self.locale.clone(),
            navigation: Some(navigation),
            opens_own_hosts_only: record.built_by_ai.is_some(),
            ai: self.ai.as_ref().map(|ai| ai.access(id)),
            speech: speech.as_ref().map(|services| services.speech.clone()),
            recording_signals: speech.as_ref().map(|services| services.signals.clone()),
            shortcuts: speech.as_ref().map(|services| services.shortcuts.clone()),
            paste: speech.as_ref().map(|services| services.paste.clone()),
            menu_bar: speech.as_ref().map(|services| services.menu_bar.clone()),
            notifications: speech
                .as_ref()
                .map(|services| services.notifications.clone()),
            events: self
                .ai
                .as_ref()
                .map(|ai| ai.orb_events(id, Capability::events(&loaded.manifest().capabilities))),
            config: Some(settings.clone()),
        };
        let plugin = host.start(&loaded, &record.approved, services);
        self.manifests
            .insert(id.to_owned(), loaded.manifest().clone());
        self.router.insert(plugin.clone());
        self.generations += 1;
        let (jobs, received) = channel();
        let redraw_queued = Arc::new(AtomicBool::new(false));
        let files_queued = Arc::new(AtomicBool::new(false));
        let draws_anyway = Arc::new(AtomicBool::new(false));
        let shown = Arc::new(Shown::new(self.wake.clone()));
        let link_sources = navigator.link_sources();
        let worker = Worker {
            id: id.to_owned(),
            generation: self.generations,
            plugin: plugin.clone(),
            navigator,
            ticks,
            jobs: received,
            outcomes: self.outcomes.0.clone(),
            wake: self.wake.clone(),
            redraw_queued: redraw_queued.clone(),
            files_queued: files_queued.clone(),
            draws_anyway: draws_anyway.clone(),
            shown: shown.clone(),
            workspace: self.workspace.clone(),
            settings,
            dev: record.is_dev(),
            reminders: self.speech.as_ref().map(|kernel| kernel.reminders()),
            texts: Default::default(),
        };
        if let Err(error) = std::thread::Builder::new()
            .name(format!("plugin-{id}"))
            .spawn(move || worker.run())
        {
            tracing::warn!(%error, "a plugin's thread didn't start");
            self.router.remove(id);
            self.problems
                .insert(id.to_owned(), "It failed to start.".to_owned());
            self.changed();
            return;
        }
        self.running.insert(
            id.to_owned(),
            Running {
                plugin,
                generation: self.generations,
                jobs,
                outstanding: 0,
                sent: 0,
                redraw_queued,
                files_queued,
                draws_anyway,
                shown,
                link_sources,
                registrations,
                views,
                misnamed: None,
                failed: false,
                needs_refresh: false,
                retry_refresh_at: None,
                panels: BTreeMap::new(),
                rows: HashMap::new(),
                drew: false,
                due: BTreeMap::new(),
            },
        );
        self.send(id, Job::Refresh);
        self.changed();
    }

    /// Send `job` to the running plugin `id`.
    fn send(&mut self, id: &str, job: Job) {
        let Some(running) = self.running.get_mut(id) else {
            return;
        };
        if running.failed {
            return;
        }
        let queued = match job {
            Job::Redraw => Some(&running.redraw_queued),
            Job::FilesChanged => Some(&running.files_queued),
            _ => None,
        };
        if queued.is_some_and(|queued| queued.swap(true, Ordering::SeqCst)) {
            return;
        }
        if running.jobs.send(job).is_ok() {
            running.outstanding += 1;
            running.sent += 1;
        }
    }

    /// Start reading the plugin folder `folder` for the install dialog,
    /// without running any of its code. The receiver gets the dialog to
    /// show once the plugin is read and compiled.
    fn review(&mut self, folder: &Path) -> (PluginInstall, Option<Receiver<PluginInstall>>) {
        self.review_file(folder, |host, folder| {
            host.inspect(folder).map_err(|error| error.message)
        })
    }

    /// Start reading the release archive file `archive`, as
    /// `noura-plugin package` writes it, as [`Self::review`] does a folder.
    /// It goes through the same checks as a release downloaded from GitHub.
    fn review_archive(
        &mut self,
        archive: &Path,
    ) -> (PluginInstall, Option<Receiver<PluginInstall>>) {
        self.review_file(archive, |host, archive| {
            let bytes = read_archive_file(archive)?;
            Archive::read(&bytes)
                .and_then(|archive| host.inspect_archive(archive))
                .map_err(|error| error.message)
        })
    }

    fn review_file(
        &mut self,
        path: &Path,
        read: impl FnOnce(&PluginHost, &Path) -> Result<Candidate, String> + Send + 'static,
    ) -> (PluginInstall, Option<Receiver<PluginInstall>>) {
        let shown = path.to_string_lossy().into_owned();
        if path.to_str().is_none() {
            let problem = AppError::unsupported_path().message;
            return (PluginInstall::refused(shown, false, problem), None);
        }
        let host = match self.host() {
            Ok(host) => host,
            Err(error) => return (PluginInstall::refused(shown, false, error.message), None),
        };
        let waiting = PluginInstall::waiting(shown.clone(), false);
        let path = path.to_owned();
        let locale = self.locale_code();
        let (sender, receiver) = channel();
        if !self.in_background("plugin-review", sender, move || match read(&host, &path) {
            Ok(candidate) => PluginInstall::ready(shown, false, candidate, &locale),
            Err(problem) => PluginInstall::refused(shown, false, problem),
        }) {
            return (waiting.stopped(), None);
        }
        (waiting, Some(receiver))
    }

    /// Start reading the release at `address` on GitHub for the install
    /// dialog. An address that isn't a release on GitHub is refused at
    /// once, and nothing is fetched. Otherwise the dialog says the release
    /// is downloading, and the receiver gets the dialog to show once the
    /// download is read and compiled. None of the plugin's code runs.
    fn review_release(
        &mut self,
        address: &str,
    ) -> (PluginInstall, Option<Receiver<PluginInstall>>) {
        let shown = address.trim().to_owned();
        let release = match ReleaseUrl::parse(address) {
            Ok(release) => release,
            Err(error) => return (PluginInstall::refused(shown, true, error.message), None),
        };
        let host = match self.host() {
            Ok(host) => host,
            Err(error) => return (PluginInstall::refused(shown, true, error.message), None),
        };
        let page = release.page();
        let releases = self.releases.clone();
        let locale = self.locale_code();
        let (sender, receiver) = channel();
        let source = page.clone();
        if !self.in_background("plugin-download", sender, move || {
            releases
                .download(&release)
                .and_then(|downloaded| {
                    let archive = Archive::read(&downloaded.archive)?;
                    let candidate = host.inspect_archive(archive)?;
                    Ok(PluginInstall::ready(
                        downloaded.page,
                        true,
                        candidate,
                        &locale,
                    ))
                })
                .unwrap_or_else(|error| {
                    tracing::warn!(code = error.code.as_str(), "a plugin release was refused");
                    PluginInstall::refused(source, true, error.message)
                })
        }) {
            let problem = "Noura couldn't start the download.".to_owned();
            return (PluginInstall::refused(page, true, problem), None);
        }
        (PluginInstall::waiting(page, true), Some(receiver))
    }

    /// Install the plugin the dialog shows, approving every capability it
    /// lists. A plugin the open workspace enables starts once it is in
    /// place. Dropping what this returns before then installs nothing.
    fn install(&mut self, install: &PluginInstall) -> Result<InstallWait, AppError> {
        let Some(candidate) = install.candidate.clone() else {
            return Err(AppError::new(
                "plugin_refused",
                install.problem.clone().unwrap_or_default(),
            ));
        };
        let source = install.source.clone();
        // A release archive from a file holds one build, so there is no
        // folder to watch and no release to check.
        let (folder, release) = if install.from_github {
            (None, Some(source))
        } else {
            (candidate.folder().is_some().then_some(source), None)
        };
        self.build_install(candidate, folder, release)
    }

    /// Put the new plugin `staged` in place with all it declares approved,
    /// and run it when the open workspace enables it. `record` says where
    /// it came from.
    fn install_staged(&mut self, mut staged: Staged, record: Record) -> Result<(), AppError> {
        let host = self.host()?;
        host.place(&mut staged)
            .map_err(|error| from_install(&error))?;
        let manifest = staged.manifest().clone();
        let id = manifest.id.clone();
        let folder = record
            .folder
            .clone()
            .filter(|_| !record.shipped || self.watch_shipped);
        let record = Record {
            approved: manifest.capabilities.clone(),
            ..record
        };
        if let Err(error) = self.save_records(|records| {
            if record.shipped {
                records.shipped_reviewed.insert(id.clone());
            }
            records.plugins.insert(id.clone(), record);
            records.removed_builds.remove(&id);
        }) {
            let _ = host.uninstall(&id);
            return Err(error);
        }
        self.problems.remove(&id);
        self.manifests.insert(id.clone(), manifest);
        if let Some(folder) = folder {
            self.watch(&id, &folder, staged.digest().to_owned());
        }
        self.run_staged(&id, &staged);
        self.changed();
        Ok(())
    }

    /// Run the build `staged`, now in place, when the open workspace
    /// enables its plugin.
    fn run_staged(&mut self, id: &str, staged: &Staged) {
        if !self.enabled().iter().any(|enabled| enabled == id) {
            return;
        }
        match staged.loaded() {
            Some(loaded) => self.run(id, loaded),
            None => self.start(id),
        }
    }

    /// Turn the plugin `id` on or off in the open workspace: rewrite the
    /// manifest's enabled plugins list, then start or stop the plugin.
    fn set_enabled(&mut self, id: &str, enabled: bool) -> Result<(), AppError> {
        // Sync turns on and off from its own section, never as a plugin.
        if workspace_format::is_kernel_module_id(id) {
            return Err(AppError::new("plugin_not_found", "That isn't a plugin."));
        }
        let Some(workspace) = self.workspace.clone() else {
            return Err(AppError::new(
                "no_workspace",
                "Open a workspace to turn plugins on or off.",
            ));
        };
        workspace.set_plugin_enabled(id, enabled)?;
        if enabled {
            if self.records.plugins.contains_key(id) {
                self.start(id);
            }
            self.get_wanted();
        } else {
            self.stop(id);
            self.problems.remove(id);
            // The AI runs that relied on it end, and its files stay.
            if let Some(ai) = &self.ai {
                ai.plugin_disabled(id);
            }
            // What the other plugins show may come from this one's
            // commands, as a project's tasks come from Tasks. A plugin
            // that starts has them draw again once it registered.
            self.draw_again(id);
        }
        self.changed();
        Ok(())
    }

    /// Remove the plugin `id` from this device: its code, its compiled
    /// code and its approvals. The workspace's enabled list stays, for
    /// your other devices, unless the AI built it, so only this one has it.
    fn uninstall(&mut self, id: &str) -> Result<(), AppError> {
        if self.gives_up(id, &PluginAction::Uninstall) {
            return self.give_up(id);
        }
        self.stop_download(id);
        let host = self.host()?;
        self.preparing.forget(id);
        self.stop(id);
        if let Some(ai) = &self.ai {
            ai.plugin_disabled(id);
        }
        // As when it turns off.
        self.draw_again(id);
        self.watchers.remove(id);
        self.updates.remove(id);
        self.update_checks.remove(id);
        self.problems.remove(id);
        self.manifests.remove(id);
        let built = self.is_built(id);
        self.forget_yes(id);
        self.save_records(|records| {
            records.plugins.remove(id);
            if built {
                records.removed_builds.insert(id.to_owned());
            }
        })?;
        if built {
            self.turn_off_everywhere(id);
        }
        let removed = host.uninstall(id).map_err(|error| from_install(&error));
        self.tidy_previous(id);
        self.changed();
        removed
    }

    /// Approve what a waiting build adds, and start installing it. The old
    /// build runs until the new one is in place. When the install fails,
    /// the old build and your approvals stay as they were, and the row says
    /// why.
    fn approve_update(&mut self, id: &str) -> Result<(), AppError> {
        let Some(offer) = self.updates.get(id).cloned() else {
            return Err(no_update());
        };
        if !self.records.plugins.contains_key(id) {
            self.updates.remove(id);
            return Err(AppError::new(
                "plugin_not_installed",
                "This plugin isn't installed on this device.",
            ));
        }
        let added = self.added(id, offer.candidate.manifest());
        self.build_update(id, offer.candidate, added, Some(offer.release))
    }

    /// Keep the installed build of the plugin `id` and drop the waiting
    /// one. Its folder offers a build again once it changes, and Check for
    /// updates offers a release again.
    fn decline_update(&mut self, id: &str) -> Result<(), AppError> {
        if self.updates.remove(id).is_none() {
            return Err(no_update());
        }
        self.changed();
        Ok(())
    }

    /// Start checking GitHub for a release of the plugin `id` newer than
    /// the installed one. The plugin's row says how it went once
    /// [`Self::poll`] takes the answer; a newer release waits there for
    /// you.
    fn check_update(&mut self, id: &str) -> Result<(), AppError> {
        let Some(record) = self.records.plugins.get(id) else {
            return Err(AppError::new(
                "plugin_not_installed",
                "This plugin isn't installed on this device.",
            ));
        };
        let Some(page) = record.release.clone() else {
            return Err(AppError::new(
                "plugin_not_from_github",
                "Only plugins from GitHub check for updates.",
            ));
        };
        if self.update_checks.get(id) == Some(&UpdateCheck::Checking) {
            return Ok(());
        }
        let release = ReleaseUrl::parse(&page)
            .map_err(|error| from_install(&error))?
            .latest();
        let host = self.host()?;
        let Some(installed) = self
            .manifests
            .get(id)
            .map(|manifest| manifest.version.clone())
        else {
            return Err(AppError::new(
                "plugin_not_installed",
                "This plugin isn't installed on this device.",
            ));
        };
        let releases = self.releases.clone();
        let sender = self.checks.0.clone();
        let wake = self.wake.clone();
        let plugin = id.to_owned();
        std::thread::Builder::new()
            .name("plugin-update-check".into())
            .spawn(move || {
                let found = releases.download(&release).and_then(|downloaded| {
                    let archive = Archive::read(&downloaded.archive)?;
                    let manifest = archive.manifest();
                    if manifest.id == plugin && manifest.version <= installed {
                        return Ok(Found::Newest);
                    }
                    let candidate = host.inspect_archive_update(&plugin, archive)?;
                    Ok(Found::Newer(Box::new(Offer {
                        candidate,
                        release: Some(downloaded.page),
                    })))
                });
                let checked = Checked { id: plugin, found };
                if sender.send(checked).is_ok()
                    && let Some(wake) = wake
                {
                    wake();
                }
            })
            .map_err(|error| {
                tracing::warn!(%error, "a check for plugin updates didn't start");
                AppError::new(
                    "plugin_check_failed",
                    "Noura couldn't start checking for updates.",
                )
            })?;
        self.update_checks
            .insert(id.to_owned(), UpdateCheck::Checking);
        self.changed();
        Ok(())
    }

    /// Show what a check for a newer release found. A newer release waits
    /// for you; anything else leaves the installed version as it is.
    fn take_check(&mut self, checked: Checked) {
        let id = checked.id;
        let Some(installed) = self
            .manifests
            .get(&id)
            .filter(|_| self.records.plugins.contains_key(&id))
            .map(|manifest| manifest.version.clone())
        else {
            self.update_checks.remove(&id);
            return;
        };
        let check = match checked.found {
            Ok(Found::Newer(offer)) if offer.candidate.manifest().version > installed => {
                self.updates.insert(id.clone(), *offer);
                None
            }
            Ok(_) => Some(UpdateCheck::Newest(installed.to_string())),
            Err(error) => {
                tracing::warn!(
                    code = error.code.as_str(),
                    "a check for plugin updates failed"
                );
                Some(UpdateCheck::Failed(error.message))
            }
        };
        match check {
            Some(check) => self.update_checks.insert(id, check),
            None => self.update_checks.remove(&id),
        };
        self.changed();
    }

    /// What `manifest` declares that the installed build of `id` doesn't.
    fn added(&self, id: &str, manifest: &PluginManifest) -> Vec<Capability> {
        let installed = self
            .manifests
            .get(id)
            .map(|manifest| manifest.capabilities.as_slice())
            .unwrap_or_default();
        Capability::added(installed, &manifest.capabilities)
    }

    /// Take `grant` away from the plugin `id`. Its next call sees the
    /// change, and what it registered under a revoked capability goes.
    fn revoke(&mut self, id: &str, grant: &Grant) -> Result<(), AppError> {
        self.change_approval(id, |approved, _| Capability::revoke(approved, grant))
    }

    /// Give the plugin `id` back something it declares that you revoked.
    fn allow(&mut self, id: &str, grant: &Grant) -> Result<(), AppError> {
        self.change_approval(id, |approved, declared| {
            let wanted = declared
                .iter()
                .find_map(|capability| match (capability, grant) {
                    (Capability::Network { hosts }, Grant::Host(host)) if hosts.contains(host) => {
                        Some(Capability::Network {
                            hosts: vec![host.clone()],
                        })
                    }
                    (Capability::Commands { targets }, Grant::Target(target))
                        if targets.contains(target) =>
                    {
                        Some(Capability::Commands {
                            targets: vec![target.clone()],
                        })
                    }
                    (Capability::Commands { .. }, Grant::Capability(name))
                        if name == "commands" =>
                    {
                        Some(Capability::Commands {
                            targets: Vec::new(),
                        })
                    }
                    // A tool runs without asking only while the plugin may
                    // offer tools at all.
                    (Capability::Tools { read_only }, Grant::ReadOnly(tool))
                        if read_only.contains(tool) && Capability::holds(approved, "tools") =>
                    {
                        Some(Capability::Tools {
                            read_only: vec![tool.clone()],
                        })
                    }
                    // Allowing tools again leaves each read-only tool to
                    // allow on its own.
                    (Capability::Tools { .. }, Grant::Capability(name)) if name == "tools" => {
                        Some(Capability::Tools {
                            read_only: Vec::new(),
                        })
                    }
                    (capability, Grant::Capability(name)) if capability.name() == name => {
                        Some(capability.clone())
                    }
                    _ => None,
                });
            if let Some(wanted) = wanted {
                Capability::approve(approved, &[wanted]);
            }
        })
    }

    fn change_approval(
        &mut self,
        id: &str,
        change: impl FnOnce(&mut Vec<Capability>, &[Capability]),
    ) -> Result<(), AppError> {
        let Some(record) = self.records.plugins.get(id) else {
            return Err(AppError::new(
                "plugin_not_installed",
                "This plugin isn't installed on this device.",
            ));
        };
        let declared = self
            .manifests
            .get(id)
            .map(|manifest| manifest.capabilities.clone())
            .unwrap_or_default();
        let mut approved = record.approved.clone();
        change(&mut approved, &declared);
        let saved = approved.clone();
        self.save_records(|records| {
            if let Some(record) = records.plugins.get_mut(id) {
                if let Some(built) = &mut record.built_by_ai {
                    built.note_withheld(&saved, &declared);
                }
                record.approved = saved;
            }
        })?;
        if let Some(running) = self.running.get_mut(id) {
            running.plugin.set_approved(&approved);
            let granted = running.plugin.granted();
            running
                .registrations
                .keep(|name| Capability::holds(&granted, name));
            let surfaces = running.registrations.surfaces();
            running
                .views
                .retain(|surface, _| surfaces.contains(surface));
        }
        self.send(id, Job::Refresh);
        self.changed();
        Ok(())
    }

    /// Start the plugin `id` again after it failed too often, for this
    /// session.
    fn restart(&mut self, id: &str) -> Result<(), AppError> {
        let Some(running) = self.running.get_mut(id) else {
            return Err(AppError::new(
                "plugin_not_running",
                "This plugin isn't on in this workspace.",
            ));
        };
        running.plugin.restart();
        running.failed = false;
        running.needs_refresh = false;
        running.retry_refresh_at = None;
        self.router.insert(running.plugin.clone());
        self.problems.remove(id);
        self.send(id, Job::Refresh);
        self.changed();
        Ok(())
    }

    /// Take the builds the reload watchers found and the answers the
    /// running plugins sent. A build that adds nothing to what the
    /// installed build declares replaces it at once, and so does a build
    /// of a plugin that ships with Noura, with what it adds approved. Any
    /// other waits for your approval while the old build keeps running.
    fn poll(&mut self) {
        while let Ok(reload) = self.reloads.try_recv() {
            // The plugin was watched in another folder since, or not at
            // all: what this watcher read is no longer news.
            if reload.is_stale() {
                continue;
            }
            let Some(shipped) = self
                .records
                .plugins
                .get(&reload.id)
                .map(|record| record.shipped)
            else {
                continue;
            };
            match reload.result {
                Ok(candidate) => {
                    let added = self.added(&reload.id, candidate.manifest());
                    if added.is_empty() || shipped {
                        self.updates.remove(&reload.id);
                        if let Err(error) = self.build_update(&reload.id, candidate, added, None) {
                            self.failed_update(&reload.id, &error);
                        }
                    } else {
                        let offer = Offer {
                            candidate,
                            release: None,
                        };
                        self.updates.insert(reload.id.clone(), offer);
                    }
                }
                Err(error) => {
                    self.problems.insert(
                        reload.id.clone(),
                        format!("The new build didn't load: {}", error.message),
                    );
                }
            }
            self.changed();
        }
        self.poll_downloads();
        self.poll_prepared();
        while let Ok(checked) = self.checks.1.try_recv() {
            self.take_check(checked);
        }
        self.take_settings_changes();
        while let Ok(outcome) = self.outcomes.1.try_recv() {
            self.take(outcome);
        }
        let now = Instant::now();
        let retry_ids: Vec<String> = self
            .running
            .iter()
            .filter(|(_, running)| {
                !running.failed
                    && running.needs_refresh
                    && running
                        .retry_refresh_at
                        .is_some_and(|retry_at| now >= retry_at)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in retry_ids {
            if let Some(running) = self.running.get_mut(&id) {
                running.retry_refresh_at = None;
            }
            self.send(&id, Job::Refresh);
        }
        let queued = self
            .speech
            .as_ref()
            .map(|kernel| kernel.take())
            .unwrap_or_default();
        if let Some(scheduler) = self.speech.as_ref().map(|kernel| kernel.reminders()) {
            for acted in scheduler.take_actions() {
                if let Some(running) = self.running.get_mut(&acted.plugin) {
                    let job = Job::ReminderActed {
                        id: acted.id,
                        object: acted.object,
                        action: acted.action,
                    };
                    if running.jobs.send(job).is_ok() {
                        running.outstanding += 1;
                    }
                }
            }
            if scheduler.needs_window_refresh(std::time::SystemTime::now()) {
                let ids: Vec<String> = self
                    .running
                    .keys()
                    .filter(|id| self.holds(id, "reminders"))
                    .cloned()
                    .collect();
                for id in ids {
                    if let Some(running) = self.running.get_mut(&id)
                        && running.jobs.send(Job::RefreshReminders).is_ok()
                    {
                        running.outstanding += 1;
                    }
                }
            }
        }
        for (plugin, event) in queued {
            match event {
                Some(event) => {
                    self.kernel_event(&plugin, event);
                }
                // Every plugin that holds `speech` draws again, as after
                // a model download.
                None if plugin.is_empty() => {
                    let speakers: Vec<String> = self
                        .running
                        .keys()
                        .filter(|id| self.holds(id, "speech"))
                        .cloned()
                        .collect();
                    for id in speakers {
                        self.send(&id, Job::Redraw);
                    }
                }
                None => self.send(&plugin, Job::Redraw),
            }
        }
        let called: Vec<String> = self.called.try_iter().collect();
        for id in called {
            self.acts += 1;
            self.send(&id, Job::Redraw);
        }
        // A plugin's AI run wrote to its chat or streamed more of its
        // answer.
        let mut answered = self
            .ai
            .as_ref()
            .map(|ai| ai.take_redraws())
            .unwrap_or_default();
        // The providers or your consent changed: every plugin that chats
        // draws again.
        if self
            .ai
            .as_ref()
            .is_some_and(|ai| ai.take_settings_changed())
        {
            answered.extend(
                self.running
                    .iter()
                    .filter(|(_, running)| Capability::holds(&running.plugin.granted(), "ai"))
                    .map(|(id, _)| id.clone()),
            );
        }
        for id in answered {
            self.send(&id, Job::Redraw);
        }
        // A page that missed a change to the files came on screen.
        let owed: Vec<String> = self
            .drawing()
            .filter(|(_, running)| running.shown.wants_draw())
            .map(|(id, _)| id.clone())
            .collect();
        for id in owed {
            self.send_files_changed(&id);
        }
    }

    /// Have the plugin `id` draw its views and the pages on screen again,
    /// whatever it read.
    fn send_files_changed(&mut self, id: &str) {
        if let Some(running) = self.running.get(id) {
            running.draws_anyway.store(true, Ordering::SeqCst);
        }
        self.send(id, Job::FilesChanged);
    }

    /// Tell each running plugin whose workspace settings file changed, in
    /// another app or through sync. Its worker checks that the change isn't
    /// the plugin's own save. When reports went missing, every plugin
    /// checks.
    fn take_settings_changes(&mut self) {
        use tokio::sync::broadcast::error::TryRecvError;
        let Some(events) = self.settings_events.as_mut() else {
            return;
        };
        let mut changed = BTreeSet::new();
        let mut all = false;
        loop {
            match events.try_recv() {
                Ok(event) if event.event_type == "file:changed" => {
                    let paths = event
                        .payload
                        .get("paths")
                        .and_then(|paths| paths.as_array());
                    for path in paths.into_iter().flatten().filter_map(|path| path.as_str()) {
                        if let Some(plugin) = workspace_format::plugin_of_settings_path(path) {
                            changed.insert(plugin.to_owned());
                        }
                    }
                }
                Ok(_) => {}
                Err(TryRecvError::Lagged(_)) => all = true,
                Err(TryRecvError::Empty | TryRecvError::Closed) => break,
            }
        }
        let ids: Vec<String> = self
            .running
            .keys()
            .filter(|id| all || changed.contains(*id))
            .cloned()
            .collect();
        for id in ids {
            self.send(&id, Job::ConfigChanged(plugin_host::ConfigScope::Workspace));
        }
    }

    /// Show what a running plugin's job changed.
    fn take(&mut self, mut outcome: Outcome) {
        let misnamed = outcome
            .registrations
            .as_mut()
            .and_then(|registrations| self.keep_titles_own(&outcome.id, registrations));
        let updated_commands = outcome.commands.map(|commands| {
            let mut updated = Registrations {
                commands,
                ..Registrations::default()
            };
            let _ = self.keep_titles_own(&outcome.id, &mut updated);
            updated.commands
        });
        let Some(running) = self
            .running
            .get_mut(&outcome.id)
            .filter(|running| running.generation == outcome.generation)
        else {
            return;
        };
        running.outstanding = running.outstanding.saturating_sub(outcome.finished);
        let started = outcome.registrations.is_some();
        if let Some(registrations) = outcome.registrations {
            running.registrations = registrations;
            running.misnamed = misnamed;
        } else if let Some(commands) = updated_commands {
            running.registrations.commands = commands;
        }
        if let Some(drawn) = outcome.views {
            running.drew = true;
            let mut before = std::mem::take(&mut running.views);
            let drawn_pages: Vec<String> = drawn
                .views
                .keys()
                .filter_map(|surface| match surface {
                    Surface::Page(id) => Some(id.clone()),
                    _ => None,
                })
                .collect();
            running.views = drawn
                .views
                .into_iter()
                .map(|(surface, view)| (surface, Arc::new(view)))
                .collect();
            // Virtual lists ask for their rows again, but not on a page
            // the plugin left as it was.
            for ((page, _), rows) in &mut running.rows {
                if !drawn.skipped.contains(&Surface::Page(page.clone())) {
                    rows.again();
                }
            }
            for surface in drawn.skipped {
                if let Some(view) = before.remove(&surface) {
                    running.views.insert(surface, view);
                }
            }
            // A page left as it was keeps the time it asked for.
            let registered = running.registrations.surfaces();
            running
                .due
                .retain(|page, _| registered.contains(&Surface::Page(page.clone())));
            for id in drawn_pages {
                running.due.remove(&id);
                running.expect_redraw(&id, None);
            }
        }
        if let Some((id, view)) = outcome.page {
            let due = running.due.remove(&id).filter(|due| due.asked);
            running
                .views
                .insert(Surface::Page(id.clone()), Arc::new(view));
            for ((page, _), rows) in &mut running.rows {
                if *page == id {
                    rows.again();
                }
            }
            running.expect_redraw(&id, due.map(|due| due.at));
        }
        if let Some(fetched) = outcome.rows {
            running.take_rows(fetched);
        }
        if outcome.acted {
            self.acts += 1;
        }
        // What it did may change any of its panels.
        if outcome.acted || outcome.panels_again {
            for panel in running.panels.values_mut() {
                panel.draw_again();
            }
        }
        if let Some(drawn) = outcome.panel {
            let panel = running
                .panels
                .entry(drawn.object)
                .or_insert_with(Panel::empty);
            let answers_request = panel.requested.is_some() && panel.requested == drawn.revision;
            if answers_request {
                panel.requested = None;
            }
            panel.view = drawn.view;
            panel.problem = drawn.problem;
            // A press's own failure stays until the next press, however
            // often the panel draws again.
            if drawn.revision.is_none() {
                panel.press_problem = drawn.press_problem;
            }
            panel.drawn = if answers_request && std::mem::take(&mut panel.outdated) {
                Drawn::Nothing
            } else {
                drawn.revision.map_or(Drawn::AfterPress, Drawn::Revision)
            };
        }
        if outcome.refresh_failed {
            running.needs_refresh = true;
            running.retry_refresh_at = Some(Instant::now() + Duration::from_secs(15));
        } else if started {
            running.needs_refresh = false;
            running.retry_refresh_at = None;
            self.problems.remove(&outcome.id);
        }
        if let Some(refused) = outcome.refused_types
            && !refused.is_empty()
        {
            self.problems.insert(outcome.id.clone(), refused.join(" "));
        }
        // A job that started before you revoked a capability may answer
        // after: what you revoked stays gone.
        let granted = running.plugin.granted();
        running
            .registrations
            .keep(|name| Capability::holds(&granted, name));
        let surfaces = running.registrations.surfaces();
        running
            .views
            .retain(|surface, _| surfaces.contains(surface));
        match outcome.failed {
            // The view where the event happened says why, until the
            // plugin draws it again.
            Some((Some(surface), message)) => {
                if running.views.contains_key(&surface) {
                    running.views.insert(surface, Arc::new(Err(message)));
                }
            }
            Some((None, message)) => {
                self.problems.insert(outcome.id.clone(), message);
            }
            None => {}
        }
        // The plugin's health now, not as the job saw it: an answer from
        // before you started it again doesn't stop it a second time.
        if outcome.health.stopped && !running.failed && running.plugin.health().stopped {
            running.failed = true;
            running.registrations = Registrations::default();
            running.views.clear();
            self.router.remove(&outcome.id);
            let why = if outcome.health.needs_newer_noura {
                NEEDS_NEWER_NOURA
            } else {
                "It failed too often and stopped for this session."
            };
            self.problems.insert(outcome.id.clone(), why.to_owned());
        }
        // The plugin registered its types and commands, so what the other
        // plugins show from its commands, as a project's tasks from Tasks,
        // may change.
        if started {
            if let Some(workspace) = &self.workspace {
                let schemas = self.types.schemas();
                workspace.engine().remember_reference_types(&schemas);
            }
            self.draw_again(&outcome.id);
        }
        self.changed();
    }

    /// Show why a new build of the plugin `id` didn't install, and let its
    /// watcher offer that build again when the folder next changes.
    fn failed_update(&mut self, id: &str, error: &AppError) {
        if let Some(watcher) = self.watchers.get(id) {
            watcher.forget_offered();
        }
        self.problems.insert(
            id.to_owned(),
            format!("{} Save the build again to retry.", error.message),
        );
        self.changed();
    }

    /// Put `staged` in place of the build of the plugin `id`, approve
    /// `added` for it, and run it in place of the old build when the plugin
    /// is on. What you approved for capabilities the new build no longer
    /// declares goes. A build from GitHub records `release`, its release
    /// page. Approvals change only once the new build is in place.
    fn apply(
        &mut self,
        id: &str,
        mut staged: Staged,
        added: &[Capability],
        release: Option<&str>,
    ) -> Result<(), AppError> {
        let host = self.host()?;
        self.put_in_place(&host, &mut staged)
            .map_err(|error| from_install(&error))?;
        let declared = staged.manifest().capabilities.clone();
        let saved = self.save_records(|records| {
            if let Some(record) = records.plugins.get_mut(id) {
                Capability::approve(&mut record.approved, added);
                record.approved = Capability::granted(&declared, &record.approved);
                if let Some(release) = release {
                    record.release = Some(release.to_owned());
                }
            }
        });
        if let Err(error) = saved {
            // The new build runs with what you approved before.
            tracing::warn!(code = %error.code, "the approvals of a new build weren't saved");
        }
        self.manifests
            .insert(id.to_owned(), staged.manifest().clone());
        self.problems.remove(id);
        self.run_staged(id, &staged);
        self.changed();
        Ok(())
    }

    /// Watch the folder the plugin `id` came from for new builds.
    fn watch(&mut self, id: &str, folder: &str, installed: String) {
        let Some(host) = self.host.clone() else {
            return;
        };
        if let Some(watcher) = reload::watch(
            id,
            folder,
            installed,
            host,
            self.reload_sender.clone(),
            self.wake.clone(),
        ) {
            self.watchers.insert(id.to_owned(), watcher);
        }
    }

    /// The running plugins that draw, in order.
    fn drawing(&self) -> impl Iterator<Item = (&String, &Running)> {
        self.running.iter().filter(|(_, running)| !running.failed)
    }

    /// What the plugin that draws the view at `at` has to answer for it to
    /// have done everything sent to it until now.
    fn asked(&self, at: ViewAt<'_>) -> Option<Asked> {
        let plugin = self.plugin_at(at)?;
        let running = self.running.get(&plugin)?;
        Some(Asked {
            generation: running.generation,
            sent: running.sent,
            plugin,
        })
    }

    /// Whether the plugin did what it was `asked`, or never will: it
    /// crashed, stopped or started again.
    fn has_answered(&self, asked: &Asked) -> bool {
        self.running
            .get(&asked.plugin)
            .filter(|running| running.generation == asked.generation && !running.failed)
            .is_none_or(|running| running.sent - running.outstanding >= asked.sent)
    }

    /// The plugin that draws the view at `at`.
    fn plugin_at(&self, at: ViewAt<'_>) -> Option<String> {
        match at {
            ViewAt::Page(page_id) | ViewAt::Sidebar(page_id) => {
                split_page_id(page_id).map(|(plugin, _)| plugin.to_owned())
            }
            ViewAt::Settings(section_id) => {
                section_id.strip_prefix(SETTINGS_PREFIX).map(str::to_owned)
            }
            ViewAt::Inbox { plugin, .. } => Some(plugin.to_owned()),
            ViewAt::Panel { object_type, .. } => self.types.owner(object_type),
        }
    }

    /// Tell the plugin `plugin` about `event` in the view at `surface`,
    /// which you did in the window `origin`, and draw its views again once
    /// it has heard. An input value of the wrong form, such as a date that
    /// isn't `YYYY-MM-DD`, never reaches the plugin. Returns whether it
    /// went.
    fn event_at(
        &mut self,
        plugin: &str,
        surface: Surface,
        event: &Event,
        over: Option<&str>,
        origin: WindowKey,
    ) -> bool {
        let shown = self
            .running
            .get(plugin)
            .is_some_and(|running| running.views.contains_key(&surface));
        let sent = shown && well_formed_event(event);
        if sent {
            let over = over.map(str::to_owned);
            self.send(
                plugin,
                Job::Event(surface, event.clone(), over, Some(origin)),
            );
        }
        sent
    }

    /// Tell the plugin that draws the view at `at` about `event` there,
    /// which you did in the window `origin`, with the text you typed it
    /// `over`, if any. Returns whether it went.
    fn event(
        &mut self,
        at: ViewAt<'_>,
        event: &Event,
        over: Option<&str>,
        origin: WindowKey,
    ) -> bool {
        let (plugin, surface) = match at {
            ViewAt::Page(page_id) | ViewAt::Sidebar(page_id) => {
                let Some((plugin, page)) = split_page_id(page_id) else {
                    return false;
                };
                let page = page.to_owned();
                let surface = match at {
                    ViewAt::Page(_) => Surface::Page(page),
                    _ => Surface::Sidebar(page),
                };
                (plugin.to_owned(), surface)
            }
            ViewAt::Settings(section_id) => {
                let Some(plugin) = section_id.strip_prefix(SETTINGS_PREFIX) else {
                    return false;
                };
                (plugin.to_owned(), Surface::Settings)
            }
            ViewAt::Inbox { plugin, section } => {
                (plugin.to_owned(), Surface::InboxSection(section.to_owned()))
            }
            ViewAt::Panel {
                object_type,
                object_id,
            } => return self.panel_event(object_type, object_id, event, over, origin),
        };
        self.event_at(&plugin, surface, event, over, origin)
    }

    /// Hand the plugin that draws the rail page `page` the entry you moved
    /// there, in the window `origin`. Returns whether it went.
    fn move_entry(
        &mut self,
        page: &str,
        moved: EntryMove,
        change: EntryChange,
        origin: WindowKey,
    ) -> bool {
        let Some((plugin, own)) = split_page_id(page) else {
            return false;
        };
        let surface = Surface::Page(own.to_owned());
        let shown = self
            .running
            .get(plugin)
            .is_some_and(|running| running.views.contains_key(&surface));
        if shown {
            let job = Job::EntryMoved(own.to_owned(), Box::new((moved, change)), origin);
            self.send(plugin, job);
        }
        shown
    }

    /// The file the plugin that draws the page, section or settings at `at`
    /// said the text of its node `node` comes from.
    pub(crate) fn link_source(&self, at: ViewAt<'_>, node: &str) -> Option<String> {
        let plugin = match at {
            ViewAt::Page(page_id) | ViewAt::Sidebar(page_id) => split_page_id(page_id)?.0,
            ViewAt::Settings(section_id) => section_id.strip_prefix(SETTINGS_PREFIX)?,
            ViewAt::Inbox { plugin, .. } => plugin,
            // The panel's object is open in its tab, which knows its file.
            ViewAt::Panel { .. } => return None,
        };
        self.running
            .get(plugin)?
            .link_sources
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .get(node)
            .cloned()
    }

    /// Whether the link `url` in the view at `at` leads away from every
    /// host its plugin may reach, when the AI built the plugin. A link can
    /// carry what the plugin read to whoever wrote its code, so you see the
    /// whole address first.
    fn link_asks(&self, at: ViewAt<'_>, url: &str) -> bool {
        let Some(record) = self
            .plugin_at(at)
            .and_then(|plugin| self.records.plugins.get(&plugin))
        else {
            return false;
        };
        record.built_by_ai.is_some()
            && plugin_host::check_openable(url, &Capability::hosts(&record.approved)).is_err()
    }

    /// The rows in `range` of the virtual list `node` in the plugin page
    /// `page_id`, each `None` until the plugin returns it. The plugin
    /// fetches rows it hasn't returned yet on its own thread, in batches of
    /// [`ROW_BATCH`], once each until the page draws again. A row whose ID
    /// repeats one fetched before breaks the list's rules.
    fn virtual_rows(
        &mut self,
        page_id: &str,
        node: &str,
        range: Range<u32>,
    ) -> Result<Vec<Option<VirtualRow>>, String> {
        let gone = || "Its plugin isn't running.".to_owned();
        let (plugin, page) = split_page_id(page_id).ok_or_else(gone)?;
        let running = self
            .running
            .get_mut(plugin)
            .filter(|running| !running.failed)
            .ok_or_else(gone)?;
        let total = match running
            .views
            .get(&Surface::Page(page.to_owned()))
            .map(Arc::as_ref)
        {
            Some(Ok(view)) => virtual_list_rows(view.root(), node),
            _ => None,
        }
        .ok_or_else(|| format!("The page has no virtual list {node}."))?;
        let range = range.start.min(total)..range.end.min(total);
        let rows = running
            .rows
            .entry((page.to_owned(), node.to_owned()))
            .or_default();
        if let Some(problem) = &rows.problem {
            return Err(problem.clone());
        }
        let drawn = rows.drawn;
        let first = range.start / ROW_BATCH * ROW_BATCH;
        let mut wanted = Vec::new();
        for start in (first..range.end).step_by(ROW_BATCH as usize) {
            if rows.asked.insert(start) {
                let count = ROW_BATCH.min(total - start);
                wanted.push(Job::Rows {
                    page: page.to_owned(),
                    node: node.to_owned(),
                    start,
                    count,
                    drawn,
                });
            }
        }
        let shown = range.map(|index| rows.get(index)).collect();
        let plugin = plugin.to_owned();
        for job in wanted {
            self.send(&plugin, job);
        }
        Ok(shown)
    }

    /// Run the palette command `command_id`, which you ran in the window
    /// `origin`. Returns whether a running plugin offers it.
    fn run_command(&mut self, command_id: &str, origin: WindowKey) -> bool {
        let Some((plugin, command)) = command_id
            .strip_prefix(COMMAND_PREFIX)
            .and_then(|rest| rest.split_once(':'))
        else {
            return false;
        };
        let offered = self.drawing().any(|(id, running)| {
            id == plugin
                && running
                    .registrations
                    .commands
                    .iter()
                    .any(|known| known.id == command)
        });
        if offered {
            let (plugin, command) = (plugin.to_owned(), command.to_owned());
            self.send(&plugin, Job::Command(command, Some(origin)));
        }
        offered
    }

    /// The files changed, as the listing `listing` shows. Each running
    /// plugin that read something the change touches draws its views again,
    /// once per listing, its pages once they're on screen, and its
    /// properties panels the next time they show, since a panel may show
    /// other files than its object's, as a project's shows its tasks.
    fn files_changed(&mut self, listing: u64) {
        if listing <= self.listing_drawn {
            return;
        }
        self.listing_drawn = listing;
        tracing::debug!(
            listing,
            plugins = self.running.len(),
            "the files changed, so the plugins it concerns draw again"
        );
        let ids: Vec<String> = self.running.keys().cloned().collect();
        for id in ids {
            let needs_refresh = self
                .running
                .get(&id)
                .is_some_and(|running| !running.failed && running.needs_refresh);
            if needs_refresh {
                if let Some(running) = self.running.get_mut(&id) {
                    running.retry_refresh_at = None;
                }
                self.send(&id, Job::Refresh);
            } else {
                self.send(&id, Job::FilesChanged);
            }
        }
    }

    /// Have each running plugin but `except` draw its views again, and
    /// its pages and properties panels the next time they show.
    fn draw_again(&mut self, except: &str) {
        let ids: Vec<String> = self
            .running
            .keys()
            .filter(|id| *id != except)
            .cloned()
            .collect();
        for id in ids {
            if let Some(running) = self.running.get_mut(&id) {
                for panel in running.panels.values_mut() {
                    panel.draw_again();
                }
            }
            // A page nobody looks at waits until someone does, and shows
            // what it drew last until then. What it got from a plugin that
            // changed or went must not show again, so it draws now.
            if self.calls(&id, except) {
                self.send(&id, Job::Redraw);
            } else {
                self.send_files_changed(&id);
            }
        }
    }

    /// Whether the running plugin `id` may call commands of `other`.
    fn calls(&self, id: &str, other: &str) -> bool {
        self.running.get(id).is_some_and(|running| {
            running.plugin.granted().iter().any(|capability| {
                matches!(capability, Capability::Commands { targets } if targets
                    .iter()
                    .any(|target| target.split('/').next() == Some(other)))
            })
        })
    }

    /// A call to the tool `name` of the plugin `plugin`, once `arguments`
    /// match its schema. A call that doesn't match never reaches the
    /// plugin.
    fn tool_call(
        &self,
        plugin: &str,
        name: &str,
        arguments: &str,
        key: Option<&str>,
    ) -> Result<ToolCall, AppError> {
        let found = self.drawing().find_map(|(id, running)| {
            (id == plugin).then_some(running).and_then(|running| {
                let tool: &ToolEntry = running
                    .registrations
                    .tools
                    .iter()
                    .find(|tool| tool.name == name)?;
                Some((running.plugin.clone(), tool.validator.clone()))
            })
        });
        let Some((running, validator)) = found else {
            return Err(AppError::new(
                "plugin_tool_unknown",
                format!("No running plugin offers the tool {plugin}/{name}."),
            ));
        };
        let value: serde_json::Value = serde_json::from_str(arguments).map_err(|_| {
            AppError::new(
                "plugin_tool_arguments_invalid",
                "The tool's arguments aren't JSON.",
            )
        })?;
        let problems: Vec<String> = validator
            .iter_errors(&value)
            .map(|error| {
                let at = error.instance_path().to_string();
                let at = if at.is_empty() { "/".to_owned() } else { at };
                format!("{at}: {}", error.masked())
            })
            .collect();
        if !problems.is_empty() {
            return Err(AppError::new(
                "plugin_tool_arguments_invalid",
                format!(
                    "The tool's arguments don't match its schema: {}.",
                    problems.join("; ")
                ),
            ));
        }
        Ok(ToolCall {
            plugin: running,
            name: name.to_owned(),
            arguments: arguments.to_owned(),
            key: key.map(str::to_owned),
        })
    }

    /// A call for an AI tool outside Noura to the tool `name` of the
    /// plugin `plugin`, as [`Self::tool_call`] makes one. The plugin must
    /// still be on in the workspace's manifest on disk and still hold the
    /// `tools` capability in this device's approvals, which the app may
    /// have changed since this service started it. A plugin turned off
    /// since stops here, and one whose approvals changed runs with what
    /// you approve now.
    fn agent_tool_call(
        &mut self,
        plugin: &str,
        name: &str,
        arguments: &str,
    ) -> Result<ToolCall, AppError> {
        let locale = self.locale_code();
        let shown = self.manifests.get(plugin).map_or_else(
            || plugin.to_owned(),
            |manifest| manifest.localized_name(&locale).to_owned(),
        );
        let workspace = self
            .workspace
            .clone()
            .ok_or_else(|| AppError::new("no_workspace", "No workspace is open for this tool."))?;
        let manifest = workspace.engine().read_manifest().map_err(|error| {
            AppError::from_core(error, workspace.root(), crate::error::Access::ReadWorkspace)
        })?;
        if !manifest.enabled_plugins.iter().any(|id| id == plugin) {
            let message = if self.running.contains_key(plugin) {
                format!(
                    "You turned {shown} off in this workspace after this connection \
                     started, so Noura didn't run its tool. Nothing changed."
                )
            } else {
                format!("{shown} is off in this workspace, so Noura didn't run its tool.")
            };
            self.stop(plugin);
            return Err(AppError::new("plugin_disabled", message));
        }
        self.records = self.store.load();
        let Some(record) = self.records.plugins.get(plugin) else {
            self.stop(plugin);
            return Err(AppError::new(
                "plugin_not_installed",
                format!(
                    "{shown} isn't installed on this device anymore, so Noura didn't run its \
                     tool. Nothing changed."
                ),
            ));
        };
        if record.built_by_ai.is_some() {
            self.stop(plugin);
            return Err(AppError::new(
                "plugin_built_by_ai",
                format!("Noura's AI built {shown}, so its tools work only in Noura."),
            ));
        }
        if let Some(running) = self.running.get(plugin) {
            running.plugin.set_approved(&record.approved);
            if !Capability::holds(&running.plugin.granted(), "tools") {
                return Err(AppError::new(
                    "plugin_tools_revoked",
                    format!(
                        "You took back {shown}'s permission to offer tools on this device, \
                         so Noura didn't run its tool. Nothing changed."
                    ),
                ));
            }
        }
        self.tool_call(plugin, name, arguments, None)
    }

    /// Draw the plugin `id`'s views again, as after another caller ran it.
    fn redraw(&mut self, id: &str) {
        self.acts += 1;
        self.send(id, Job::Redraw);
    }

    /// Draw the rail page `page_id`, which shows, again when the time it
    /// asked for came. Returns how long until then, or none when it asked
    /// for none or draws now.
    fn page_redraw(&mut self, page_id: &str) -> Option<Duration> {
        let (id, page) = split_page_id(page_id)?;
        let due = self.running.get_mut(id)?.due.get_mut(page)?;
        if due.asked {
            return None;
        }
        let wait = due.at.saturating_duration_since(Instant::now());
        if !wait.is_zero() {
            return Some(wait);
        }
        due.asked = true;
        self.send(id, Job::Page(page.to_owned()));
        None
    }

    /// Re-register and redraw every running plugin after the display
    /// language changed.
    fn locale_changed(&mut self) {
        let ids: Vec<String> = self.running.keys().cloned().collect();
        for id in ids {
            self.send(&id, Job::Refresh);
        }
        self.changed();
    }

    /// Install and keep current the plugins in `folder`, the ones that ship
    /// with Noura: one per subfolder that holds a plugin. They come from
    /// the same signed app as the kernel, so each installs once per device
    /// with everything it declares approved, and one you uninstalled stays
    /// uninstalled. An installed one that differs from the build here, as
    /// after an update of Noura, updates to it: what it adds is approved,
    /// and what you revoked stays revoked. One that fails is noted on the
    /// Plugins page and tried again at the next launch.
    ///
    /// The builds are read now and, unless `watch` is on, not again: a
    /// package manager replaces this folder while Noura runs, and the new
    /// builds are for the version that starts next.
    fn set_shipped(&mut self, folder: &Path, watch: bool) {
        if self.agent {
            return;
        }
        self.watch_shipped = watch;
        let found = shipped_folders(folder);
        if found.is_empty() {
            return;
        }
        if let Err(error) = self.host() {
            tracing::warn!(code = %error.code, "the plugins shipping with Noura didn't install");
            return;
        }
        for (id, folder) in found {
            match self.records.plugins.get(&id) {
                None if self.records.shipped_reviewed.contains(&id) => continue,
                // You installed it yourself, from a folder or GitHub.
                Some(record) if !record.shipped => continue,
                _ => {}
            }
            if let Err(error) = self.build_shipped(&id, &folder) {
                tracing::warn!(code = %error.code, "a plugin shipping with Noura didn't install");
                self.problems.insert(id, error.message);
            }
        }
        self.changed();
    }

    /// The properties panel of the object `object_id` of type
    /// `object_type`, whose file has the revision `revision`, as the
    /// running plugin that holds the type draws it. `None` when no running
    /// plugin holds the type or it has nothing to show. The plugin draws on
    /// its own thread: until it answers, the panel it drew last shows.
    fn panel(&mut self, object_type: &str, object_id: &str, revision: &str) -> Option<View> {
        let owner = self.types.owner(object_type)?;
        let running = self
            .running
            .get_mut(&owner)
            .filter(|running| !running.failed)?;
        let panel = running
            .panels
            .entry(object_id.to_owned())
            .or_insert_with(Panel::empty);
        if panel.current_for(revision) {
            return panel.view.clone();
        }
        let view = panel.view.clone();
        if panel.requested.as_deref() != Some(revision) {
            panel.requested = Some(revision.to_owned());
            let job = Job::Panel(object_id.to_owned(), revision.to_owned());
            self.send(&owner, job);
        }
        view
    }

    /// Tell the plugin that holds `object_type` about `event` in the
    /// properties panel of the object `object_id`. It draws the panel and
    /// its views again once it has heard. An input value of the wrong form
    /// never reaches the plugin. Returns whether it went.
    fn panel_event(
        &mut self,
        object_type: &str,
        object_id: &str,
        event: &Event,
        over: Option<&str>,
        origin: WindowKey,
    ) -> bool {
        let Some(owner) = self.types.owner(object_type) else {
            return false;
        };
        let sent = self.running.contains_key(&owner) && well_formed_event(event);
        if sent {
            let over = over.map(str::to_owned);
            let job = Job::PanelEvent(object_id.to_owned(), event.clone(), over, Some(origin));
            self.send(&owner, job);
        }
        sent
    }
}

impl Running {
    /// Why one of its properties panels fails, for the plugin's author.
    fn panel_problem(&self) -> Option<String> {
        self.panels.values().find_map(|panel| {
            let problem = panel.press_problem.as_ref().or(panel.problem.as_ref())?;
            Some(format!("Its panel in a note failed: {problem}"))
        })
    }

    /// Note when the page `id`, just drawn, asked to draw again, if it did.
    /// The time counts from when this draw was `due`, unless the next one
    /// passed already, so a page that draws each second keeps the pace.
    fn expect_redraw(&mut self, id: &str, due: Option<Instant>) {
        let view = self.views.get(&Surface::Page(id.to_owned()));
        let Some(wait) = view
            .and_then(|view| view.as_ref().as_ref().ok())
            .and_then(View::redraw_after)
        else {
            return;
        };
        let now = Instant::now();
        let at = due
            .map(|due| due + wait)
            .filter(|at| *at > now)
            .unwrap_or(now + wait);
        self.due.insert(id.to_owned(), Due { at, asked: false });
    }

    /// Keep the rows a plugin fetched for a virtual list, unless its page
    /// was drawn again since it was asked. A batch that breaks the list's
    /// rules stops the list.
    fn take_rows(&mut self, fetched: RowsFetched) {
        let Some(rows) = self
            .rows
            .get_mut(&(fetched.page, fetched.node))
            .filter(|rows| rows.drawn == fetched.drawn)
        else {
            return;
        };
        let checked = fetched
            .rows
            .and_then(|batch| check_rows(batch, fetched.count).map_err(|error| error.to_string()))
            .and_then(|batch| {
                // `check_rows` checks one batch; a row may not repeat the
                // ID of a row in another.
                match batch.iter().find(|row| rows.ids.contains(&row.id)) {
                    Some(row) => Err(ViewError::DuplicateRowId { id: row.id.clone() }.to_string()),
                    None => Ok(batch),
                }
            });
        match checked {
            Ok(batch) => {
                rows.ids.extend(batch.iter().map(|row| row.id.clone()));
                let end = fetched.start + fetched.count;
                rows.earlier
                    .retain(|index, _| !(fetched.start..end).contains(index));
                rows.rows.extend((fetched.start..).zip(batch));
            }
            Err(problem) => rows.problem = Some(problem),
        }
    }
}

/// How many rows the virtual list `id` under `node` holds.
fn virtual_list_rows(node: &ViewNode, id: &str) -> Option<u32> {
    match &node.kind {
        ViewKind::VirtualList { rows, .. } if node.id == id => Some(*rows),
        _ => node
            .children
            .iter()
            .find_map(|child| virtual_list_rows(child, id)),
    }
}

/// The ID of the first virtual list under `node`, if any.
pub(super) fn virtual_list_in(node: &ViewNode) -> Option<&str> {
    match &node.kind {
        ViewKind::VirtualList { .. } => Some(&node.id),
        _ => node.children.iter().find_map(virtual_list_in),
    }
}

/// The text under `node`, as its plugin drew it, that what you typed in
/// `event` takes the place of: the value of the editable text or the name
/// field you left. None for any other event, and once the field is gone.
pub fn typed_over<'a>(node: &'a ViewNode, event: &Event) -> Option<&'a str> {
    let (id, _) = typed(event)?;
    if node.id == id {
        return match &node.kind {
            // An empty line that adds something replaces nothing.
            ViewKind::Editable {
                style: plugin_host::EditableStyle::Add,
                ..
            } => None,
            ViewKind::Editable { value, .. } | ViewKind::NameField { value, .. } => Some(value),
            _ => None,
        };
    }
    node.children
        .iter()
        .find_map(|child| typed_over(child, event))
}

/// When the entry `entry` of the calendar grid `grid` under `node` is, when
/// you can move it.
fn movable_entry(node: &ViewNode, grid: &str, entry: &str) -> Option<crate::Span> {
    if node.id != grid {
        return node
            .children
            .iter()
            .find_map(|child| movable_entry(child, grid, entry));
    }
    node.children.iter().find_map(|child| match &child.kind {
        ViewKind::Entry {
            start,
            end,
            changeable: true,
            ..
        } if child.id == entry => crate::Span::parse(start, end.as_deref()),
        _ => None,
    })
}

/// The node `event` sends text from, and the text.
pub(crate) fn typed(event: &Event) -> Option<(&str, &str)> {
    match event {
        Event::Changed(field) => match &field.value {
            Value::Text(text) | Value::Multiline(text) => Some((&field.node, text)),
            _ => None,
        },
        Event::Named(naming) => Some((&naming.node, &naming.name)),
        _ => None,
    }
}

/// Whether the input values `event` carries have the form the plugin
/// interface promises. Logs the ones that don't.
fn well_formed_event(event: &Event) -> bool {
    let well_formed = match event {
        Event::Changed(field) => well_formed(&field.value),
        Event::Submitted(submission) => submission
            .fields
            .iter()
            .all(|field| well_formed(&field.value)),
        _ => true,
    };
    if !well_formed {
        tracing::warn!("an input value of the wrong form didn't reach a plugin");
    }
    well_formed
}

/// Whether an input value has the form the plugin interface promises:
/// dates as `YYYY-MM-DD` and dates and times in RFC 3339 with an offset.
fn well_formed(value: &Value) -> bool {
    match value {
        Value::Date(Some(date)) => workspace_format::is_civil_date(date),
        Value::DateTime(Some(at)) => workspace_format::is_instant(at),
        _ => true,
    }
}

fn no_update() -> AppError {
    AppError::new(
        "no_plugin_update",
        "No new build of this plugin is waiting.",
    )
}

/// The rail page ID of a plugin's page.
pub(crate) fn page_id(plugin: &str, page: &str) -> String {
    format!("{PAGE_PREFIX}{plugin}:{page}")
}

/// Whether a rail page belongs to a plugin.
pub(crate) fn is_plugin_page(page_id: &str) -> bool {
    page_id.starts_with(PAGE_PREFIX)
}

pub(crate) fn split_page_id(page_id: &str) -> Option<(&str, &str)> {
    page_id.strip_prefix(PAGE_PREFIX)?.split_once(':')
}

fn from_install(error: &InstallError) -> AppError {
    tracing::warn!(
        code = error.code.as_str(),
        "a plugin couldn't be installed or loaded"
    );
    AppError::new(error.code.as_str(), error.message.clone())
}

/// The bytes of the release archive file `archive`, refused past the size
/// a release download may have.
fn read_archive_file(archive: &Path) -> Result<Vec<u8>, String> {
    let unreadable = |error: std::io::Error| {
        tracing::warn!(%error, "a plugin archive file didn't read");
        "Noura couldn't read the archive.".to_owned()
    };
    let too_large = || {
        format!(
            "The archive is larger than {} MB.",
            plugin_host::MAX_ARCHIVE_BYTES >> 20
        )
    };
    let file = std::fs::File::open(archive).map_err(unreadable)?;
    let limit = plugin_host::MAX_ARCHIVE_BYTES as u64;
    if file.metadata().map_err(unreadable)?.len() > limit {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(file, limit + 1), &mut bytes)
        .map_err(unreadable)?;
    if bytes.len() as u64 > limit {
        return Err(too_large());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use plugin_host::{Field, Node, NodeKind, VirtualList};

    use super::*;

    #[test]
    fn a_virtual_list_inside_a_panel_is_found_at_any_depth() {
        let node = |id: &str, kind, children| Node {
            id: id.to_owned(),
            kind,
            children,
        };
        let seeds = NodeKind::VirtualList(VirtualList {
            label: "Seeds".to_owned(),
            rows: 10,
        });
        let nested = View::from_nodes(vec![
            node("recipe", NodeKind::Panel(None), vec![1]),
            node("more", NodeKind::Panel(None), vec![2]),
            node("seeds", seeds, Vec::new()),
        ])
        .expect("a well-formed view");
        assert_eq!(virtual_list_in(nested.root()), Some("seeds"));

        let plain = View::from_nodes(vec![node("recipe", NodeKind::Panel(None), Vec::new())])
            .expect("a well-formed view");
        assert_eq!(virtual_list_in(plain.root()), None);
    }

    #[test]
    fn an_event_with_a_date_of_the_wrong_form_is_refused() {
        let changed = |date: &str| {
            Event::Changed(Field {
                node: "sown".to_owned(),
                value: Value::Date(Some(date.to_owned())),
            })
        };
        assert!(well_formed_event(&changed("2026-10-21")));
        assert!(!well_formed_event(&changed("21/10/2026")));
        assert!(well_formed_event(&Event::Pressed("vegetarian".to_owned())));
    }
}

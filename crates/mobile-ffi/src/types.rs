//! The typed contract between the Rust kernel and native mobile clients.
//!
//! Every type here is owned and Swift-friendly: no lifetimes, borrowed
//! slices, or core types cross the FFI boundary. The adapter in `app.rs`
//! projects `app-core`'s records and enums into these values.

/// A failure with a stable code and a message written for the person using
/// Noura, or a bridge-level error with a clear cause.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum MobileError {
    /// `app-core` refused the action, or could not complete it.
    #[error("{message}")]
    Core { code: String, message: String },
    /// The caller passed a path or value the bridge won't accept.
    #[error("{message}")]
    InvalidInput { message: String },
    /// No workspace is open for an action that needs one.
    #[error("{message}")]
    NotReady { message: String },
    /// A background operation did not finish within the bridge's deadline.
    #[error("{message}")]
    Timeout { message: String },
    /// The feature isn't exposed by the mobile kernel yet.
    #[error("{message}")]
    Unsupported { message: String },
}

/// The platform the app shell runs on. Reported in platform info; the
/// kernel chooses its own `Platform` from the compiled target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PlatformKind {
    MacOs,
    Windows,
    Linux,
    Ios,
    Android,
    Other,
}

/// What Swift passes when it launches the kernel: explicit sandbox paths
/// and the device's formatting preferences.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileConfig {
    /// Per-device state folder, such as
    /// `Library/Application Support/Noura`. Indexes and the recent list
    /// live here, never in a workspace.
    pub app_data_path: String,
    /// The app's Documents folder, where workspaces live.
    pub documents_path: String,
    /// The host platform, for platform info shown in the app.
    pub platform: PlatformKind,
    /// BCP 47 locale tag such as `fr-CA`, when known.
    pub locale: Option<String>,
    /// IANA time zone name such as `Europe/Paris`, when known.
    pub time_zone: Option<String>,
}

/// Platform info as the app shell reported it, plus the kernel's version.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PlatformInfoSnapshot {
    pub app_data_path: String,
    pub documents_path: String,
    pub platform: PlatformKind,
    pub locale: Option<String>,
    pub time_zone: Option<String>,
    pub app_version: String,
    pub license: String,
}

/// Side effects the app-core kernel asks the native shell to carry out.
///
/// The callback fires on a Rust worker thread; Swift should dispatch the
/// UI work to the main actor without blocking the callback.
#[uniffi::export(foreign)]
pub trait PlatformBridge: Send + Sync {
    /// Open a validated `http`/`https` URL in the system browser.
    fn open_url(&self, url: String);
    /// Put plain text on the system clipboard.
    fn copy_text(&self, text: String);
    /// Open a file in the app the system chooses for its type.
    fn open_file(&self, path: String);
    /// Present the system share sheet for an absolute file path.
    fn share_file(&self, path: String);
}

/// Wakeups from the kernel's change stream.
///
/// The callback fires off the main thread and never while a bridge
/// command holds the app lock. Swift should refresh its snapshot or mark
/// the listed areas dirty; the coalesced `changes` list says which parts
/// of the view state may have moved.
#[uniffi::export(foreign)]
pub trait AppListener: Send + Sync {
    fn on_change(&self, changes: Vec<ChangeKind>);
}

/// What part of the app's view state changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ChangeKind {
    Screen,
    Recents,
    Tree,
    Tabs,
    Rail,
    Layout,
    Document,
    Notice,
    Update,
    Account,
    Settings,
    Preferences,
    Commands,
    Plugins,
    Palette,
    Window,
    Note,
    Viewer,
    WorkFinished,
    Files,
    Problems,
    Inbox,
    Ai,
}

/// Which app screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ScreenKind {
    Loading,
    Chooser,
    Workspace,
}

/// A workspace in the recent list.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RecentWorkspaceSnapshot {
    pub workspace_id: String,
    pub name: String,
    pub path: String,
}

/// The open workspace's identity and folder.
#[derive(Debug, Clone, uniffi::Record)]
pub struct WorkspaceSnapshot {
    pub id: String,
    pub name: String,
    pub root: String,
    /// The initial drawn in the workspace's square mark.
    pub mark_initial: String,
}

/// A message about an action, such as why it failed or where its result
/// went.
#[derive(Debug, Clone, uniffi::Record)]
pub struct NoticeSnapshot {
    pub title: String,
    pub message: String,
    pub kind: NoticeKind,
    pub remove_recent: Option<String>,
    pub create_note_path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum NoticeKind {
    Problem,
    Done,
}

/// A folder or file in the file tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum EntryKind {
    Folder,
    File,
}

/// One visible row of the file tree.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FileTreeRowSnapshot {
    pub name: String,
    pub relative_path: String,
    pub kind: EntryKind,
    pub depth: u32,
    pub expanded: Option<bool>,
    pub not_downloaded: bool,
}

/// A workspace problem shown in the tree and Inbox.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ProblemSnapshot {
    pub code: String,
    pub message: String,
    pub paths: Vec<String>,
    pub object_id: Option<String>,
}

/// A rename waiting in the file tree.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RenameSnapshot {
    pub relative_path: String,
    pub name: String,
    pub problem: Option<String>,
}

/// The file tree and what the workspace reports around it.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FileTreeSnapshot {
    pub workspace: Option<WorkspaceSnapshot>,
    pub rows: Vec<FileTreeRowSnapshot>,
    pub focused_path: Option<String>,
    pub focused_folder: Option<String>,
    pub renaming: Option<RenameSnapshot>,
    pub problems: Vec<ProblemSnapshot>,
    pub is_listing: bool,
}

/// A question to confirm before an action.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ConfirmationPrompt {
    pub title: String,
    pub message: String,
}

/// The result of asking to delete an item.
#[derive(Debug, Clone, uniffi::Record)]
pub struct DeleteOutcome {
    pub deleted: bool,
    pub needs_confirmation: Option<ConfirmationPrompt>,
}

/// A tab open in the window.
#[derive(Debug, Clone, uniffi::Record)]
pub struct TabSnapshot {
    pub id: u64,
    pub title: String,
    pub is_preview: bool,
    pub is_active: bool,
    pub relative_path: Option<String>,
    pub page_id: Option<String>,
    pub object_id: Option<String>,
}

/// Why a file couldn't be read as text.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ErrorInfo {
    pub code: String,
    pub message: String,
}

/// A note conflict with another app's edit.
#[derive(Debug, Clone, uniffi::Record)]
pub struct NoteConflictSnapshot {
    pub file_text: String,
    pub is_reviewing: bool,
    pub confirming: Option<String>,
    pub problem: Option<String>,
}

/// An open note's editor state.
#[derive(Debug, Clone, uniffi::Record)]
pub struct NoteSnapshot {
    pub tab_id: u64,
    pub relative_path: String,
    pub name: String,
    pub text: String,
    /// The file's revision as Noura last read or saved it. Pass it back as
    /// `expected_revision` when saving.
    pub revision: String,
    pub object_id: Option<String>,
    pub object_type: Option<String>,
    pub heading_repeats_name: bool,
    pub shows_whole_file: bool,
    pub shows_source: bool,
    pub broken_properties: Option<String>,
    pub is_unsaved: bool,
    pub is_saving: bool,
    pub save_problem: Option<String>,
    pub conflict: Option<NoteConflictSnapshot>,
    pub is_deleted: bool,
    pub restore_problem: Option<String>,
    pub name_problem: Option<String>,
    pub is_text_mode: bool,
}

/// The result of opening a file from the tree or Quick Open.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OpenFileResult {
    pub tab: Option<TabSnapshot>,
    pub note: Option<NoteSnapshot>,
    pub unreadable: Option<ErrorInfo>,
    pub opened_externally: bool,
}

/// A scriptable property value, JSON-encoded.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PropertyEntry {
    pub name: String,
    pub value_json: String,
}

/// A property change: a JSON value to set, or `None` to remove it.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PropertyUpdate {
    pub name: String,
    pub value_json: Option<String>,
}

/// A Markdown file's metadata and body as `app-core` reads it.
#[derive(Debug, Clone, uniffi::Record)]
pub struct NoteDetails {
    pub id: Option<String>,
    pub object_type: Option<String>,
    pub title: String,
    pub relative_path: String,
    pub revision: String,
    pub properties: Vec<PropertyEntry>,
    pub body: String,
}

/// Filters for full-text search through the workspace index.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SearchRequest {
    pub text: String,
    pub object_type: Option<String>,
    pub folder: Option<String>,
    pub tag: Option<String>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

/// One full-text search hit.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SearchHitSnapshot {
    pub relative_path: String,
    pub title: String,
    pub object_type: Option<String>,
    pub folder: String,
    pub snippet: String,
}

/// A page of full-text search results.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SearchResults {
    pub hits: Vec<SearchHitSnapshot>,
    pub total: u32,
    pub offset: u32,
    pub limit: u32,
}

/// A file matched by Quick Open.
#[derive(Debug, Clone, uniffi::Record)]
pub struct QuickOpenMatchSnapshot {
    pub name: String,
    pub folder: String,
    pub relative_path: String,
}

/// A file or folder link from an Inbox item.
#[derive(Debug, Clone, uniffi::Record)]
pub struct FileLinkSnapshot {
    pub label: String,
    pub relative_path: String,
    pub action: LinkActionKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LinkActionKind {
    Open,
    Reveal,
}

/// A workspace problem in the Inbox's Needs attention list.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AttentionSnapshot {
    pub message: String,
    pub links: Vec<FileLinkSnapshot>,
}

/// A note changed recently.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RecentNoteSnapshot {
    pub title: String,
    pub relative_path: String,
    pub shares_title: bool,
}

/// Whether a plugin section drew a view or failed.
#[derive(Debug, Clone, uniffi::Record)]
pub struct InboxSectionSnapshot {
    pub plugin_id: String,
    pub section_id: String,
    pub title: String,
    /// Why the plugin couldn't draw its section, when it failed.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum WaitingKind {
    Approval,
    Question,
    Review,
    Limit,
    BrowserWait,
}

/// Something in the Orbs' Waiting for you list.
#[derive(Debug, Clone, uniffi::Record)]
pub struct WaitingItemSnapshot {
    pub id: String,
    pub orb_id: String,
    pub orb_name: String,
    pub run_id: Option<String>,
    pub run_title: Option<String>,
    pub since: String,
    pub kind: WaitingKind,
    pub line: String,
    pub detail: String,
}

/// What the Inbox page shows.
#[derive(Debug, Clone, uniffi::Record)]
pub struct InboxSnapshot {
    pub greeting: String,
    pub waiting: Vec<WaitingItemSnapshot>,
    pub needs_attention: Vec<AttentionSnapshot>,
    pub sections: Vec<InboxSectionSnapshot>,
    pub recent: Vec<RecentNoteSnapshot>,
}

/// An installed or enabled plugin's row.
#[derive(Debug, Clone, uniffi::Record)]
pub struct CapabilityLineSnapshot {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum UpdateCheckState {
    Checking,
    Newest { version: String },
    Failed { message: String },
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginSnapshot {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub folder: Option<String>,
    pub installed: bool,
    pub shipped: bool,
    pub enabled: bool,
    pub running: bool,
    pub failed: bool,
    pub problem: Option<String>,
    pub approved: Vec<CapabilityLineSnapshot>,
    pub revoked: Vec<CapabilityLineSnapshot>,
    pub update: Vec<CapabilityLineSnapshot>,
    pub release: Option<String>,
    pub newer: Option<String>,
    pub update_check: Option<UpdateCheckState>,
}

/// One of the plugins that ship with the app package.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ShippedPluginSnapshot {
    pub id: String,
    pub name: String,
    pub installed: bool,
    pub enabled: bool,
    pub running: bool,
}

/// The actions Settings > Plugins sends for a plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PluginAction {
    SetEnabled { enabled: bool },
    Uninstall,
    ApproveUpdate,
    DeclineUpdate,
    CheckForUpdate,
    Restart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Appearance {
    Light,
    Dark,
    MatchSystem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TextSize {
    Small,
    Default,
    Large,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LineWidth {
    Narrow,
    Default,
    Full,
}

/// This device's appearance and editor preferences.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PreferencesSnapshot {
    pub appearance: Appearance,
    pub text_size: TextSize,
    pub line_width: LineWidth,
    pub zoom: u32,
    pub spell_check: bool,
    pub files_in_every_sidebar: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SettingsGroup {
    ThisComputer,
    Workspace,
    App,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct SettingsSectionSnapshot {
    pub id: String,
    pub title: String,
    pub group: SettingsGroup,
    pub keywords: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AccountPhaseKind {
    SignedOut,
    SigningIn,
    WaitingForApproval,
    Recovering,
    SignedIn,
    ResetCode,
    KitLost,
    ChainStopped,
    Removed,
    Retired,
}

/// A minimal projection of the sync account for Settings.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountSummary {
    pub phase: AccountPhaseKind,
    pub signed_in: bool,
    pub busy: bool,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SyncPhase {
    Unavailable,
    Off,
    On,
    Paused,
    Unreachable,
    NotConnected,
    AccountLost,
}

/// A minimal projection of the open workspace's sync state for Settings.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncSummary {
    pub phase: SyncPhase,
    pub pending: u32,
    pub has_conflicts: bool,
    pub last_error: Option<String>,
    pub last_success: Option<String>,
    pub busy: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct AboutLinkSnapshot {
    pub title: String,
    pub url: String,
}

/// Settings' sections, appearance choices and account/sync summary.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SettingsSnapshot {
    pub sections: Vec<SettingsSectionSnapshot>,
    pub selected_section: Option<String>,
    pub query: String,
    pub plugin_details: Option<String>,
    pub preferences: PreferencesSnapshot,
    pub account: AccountSummary,
    pub sync: SyncSummary,
    pub version: String,
    pub license: String,
    pub about_links: Vec<AboutLinkSnapshot>,
}

/// An Orb summary, once the mobile kernel exposes Orbs.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OrbSummary {
    pub id: String,
    pub title: String,
    pub summary: Option<String>,
}

/// An Orb thread summary, once the mobile kernel exposes Orbs.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OrbThreadSummary {
    pub id: String,
    pub orb_id: String,
    pub title: String,
    pub updated_at: Option<String>,
}

/// An Orb chat message, once the mobile kernel exposes Orbs.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OrbMessageSummary {
    pub id: String,
    pub thread_id: String,
    pub author: String,
    pub text: String,
    pub created_at: Option<String>,
}

/// Orbs' threads and messages. Empty until `app-core` exposes Orbs in
/// non-test mobile builds (Phase 3/4). `available` says which case this is.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OrbsSnapshot {
    pub available: bool,
    pub reason: Option<String>,
    pub orbs: Vec<OrbSummary>,
    pub threads: Vec<OrbThreadSummary>,
    pub messages: Vec<OrbMessageSummary>,
}

/// The kernel's initial state: what the app shell needs to draw its first
/// screen and remember where it is.
#[derive(Debug, Clone, uniffi::Record)]
pub struct InitialState {
    pub platform: PlatformInfoSnapshot,
    pub screen: ScreenKind,
    pub screen_problem: Option<String>,
    pub busy: bool,
    pub current_workspace: Option<WorkspaceSnapshot>,
    pub recents: Vec<RecentWorkspaceSnapshot>,
    pub preferences: PreferencesSnapshot,
}

/// A full snapshot of the window's view state after a wakeup.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AppSnapshot {
    pub platform: PlatformInfoSnapshot,
    pub screen: ScreenKind,
    pub screen_problem: Option<String>,
    pub busy: bool,
    pub workspace: Option<WorkspaceSnapshot>,
    pub recents: Vec<RecentWorkspaceSnapshot>,
    pub tree: FileTreeSnapshot,
    pub tabs: Vec<TabSnapshot>,
    pub active_tab_id: Option<u64>,
    pub active_note: Option<NoteSnapshot>,
    pub notice: Option<NoticeSnapshot>,
    pub inbox: InboxSnapshot,
    pub settings: SettingsSnapshot,
    pub plugins: Vec<PluginSnapshot>,
    pub orbs: OrbsSnapshot,
    pub preferences: PreferencesSnapshot,
}

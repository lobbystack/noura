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
    /// Whether the device is an iPad, which some texts name.
    #[uniffi(default = false)]
    pub tablet: bool,
    /// This device's user-visible name (for example, `UIDevice.current.name`).
    #[uniffi(default = None)]
    pub device_name: Option<String>,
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
    /// Open a browser authentication session for `url` with the callback URL
    /// `callback_scheme`, such as `ASWebAuthenticationSession` on iOS. The
    /// kernel polls the sync server for completion, so the session may stay
    /// open until the account leaves the signing-in phase.
    fn open_auth_url(&self, url: String, callback_scheme: String);
    /// Put plain text on the system clipboard.
    fn copy_text(&self, text: String);
    /// Open a file in the app the system chooses for its type.
    fn open_file(&self, path: String);
    /// Present the system share sheet for an absolute file path.
    fn share_file(&self, path: String);
}

/// One action button on a local reminder notification.
#[derive(Debug, Clone, uniffi::Record)]
pub struct NotificationActionSpec {
    pub id: String,
    pub label: String,
}

/// Native local-notification scheduler implemented in Swift via
/// `UNUserNotificationCenter`. Permission is requested only when
/// `request_permission` fires (on the first reminder, never at launch).
#[uniffi::export(foreign)]
pub trait NotificationBridge: Send + Sync {
    fn request_permission(&self);
    fn show(&self, key: String, title: String, body: String, actions: Vec<NotificationActionSpec>);
    fn schedule(
        &self,
        key: String,
        at_unix_secs: i64,
        title: String,
        body: String,
        actions: Vec<NotificationActionSpec>,
    );
    fn withdraw(&self, key: String);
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
    /// The text you typed that wasn't saved, to copy.
    pub copy: Option<NoticeCopySnapshot>,
}

/// Text a notice offers to copy, and what its button says.
#[derive(Debug, Clone, uniffi::Record)]
pub struct NoticeCopySnapshot {
    pub label: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum NoticeKind {
    Problem,
    Done,
    /// Something waits for your answer.
    Waiting,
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

/// One recent or matched item across workspace files and enabled plugins.
#[derive(Debug, Clone, uniffi::Record)]
pub struct UnifiedSearchItemSnapshot {
    pub id: String,
    /// One of `note`, `folder`, `attachment`, `task`, `event`, `project`, `chat`, `orb`.
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub snippet: Option<String>,
    pub relative_path: String,
    pub object_id: Option<String>,
    pub updated_at: Option<String>,
    pub color: Option<String>,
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
    /// Open the sync settings, where sync asks for your choice.
    SyncSettings,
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
    Proposal,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PluginPlatformSnapshot {
    Desktop,
    Mobile,
    Web,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginSnapshot {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub folder: Option<String>,
    pub platforms: Vec<PluginPlatformSnapshot>,
    pub installed: bool,
    pub shipped: bool,
    /// Whether Noura's AI built and installed it on this device.
    pub built_by_ai: bool,
    pub enabled: bool,
    pub running: bool,
    pub failed: bool,
    pub needs_newer_noura: bool,
    pub can_retry: bool,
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
    /// What it does, in a few words.
    pub line: String,
    pub platforms: Vec<PluginPlatformSnapshot>,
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
pub enum LanguageChoice {
    System,
    En,
    Fr,
    Es,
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

/// A plain Chat thread backed by `app-core`'s AI chat service.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ChatThreadSnapshot {
    pub id: String,
    pub title: String,
    pub updated_at: String,
}

/// One message in a plain Chat thread.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ChatMessageSnapshot {
    pub id: String,
    pub thread_id: String,
    pub role: String,
    pub status: String,
    pub text: String,
    pub created_at: String,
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

/// One device of the signed-in sync account.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountDeviceSnapshot {
    pub device: String,
    pub fingerprint: String,
    pub title: String,
    /// Optional muted label beside `title` on this device (for example,
    /// `This device`) when a real name is shown.
    pub subtitle: Option<String>,
    pub this_device: bool,
    pub recovery: bool,
    pub removed: bool,
}

/// A warning shown above the device list.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountAlertSnapshot {
    pub text: String,
    pub end_sessions: Option<String>,
    pub check_again: Option<String>,
}

/// One workspace of the account.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountWorkspaceSnapshot {
    pub workspace: String,
    pub name: String,
    pub folder: Option<String>,
}

/// A device waiting for approval, or a reset request waiting for an answer.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountRequestSnapshot {
    pub device: String,
    pub label: String,
    pub fingerprint: String,
}

/// An approval in progress, on either side.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountApprovalSnapshot {
    pub device: String,
    pub label: String,
    pub fingerprint: String,
    pub code: Option<String>,
}

/// The sign-out confirmation.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountSignOutSnapshot {
    pub last_device: bool,
}

/// A device identity named by a string label.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountLabeledDeviceSnapshot {
    pub device: String,
    pub label: String,
    pub keep: bool,
}

/// One option of a device removal confirmation.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountRemovalChoiceSnapshot {
    pub device: String,
    pub label: String,
    pub keepable: bool,
    pub keep: bool,
}

/// A device removal waiting for confirmation.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountRemovalSnapshot {
    pub target: String,
    pub label: String,
    pub with_it: Vec<AccountRemovalChoiceSnapshot>,
}

/// A recovery kit secret shown once.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountKitSnapshot {
    pub path: String,
    pub secret: String,
}

/// A kit replacement waiting for confirmation, and the devices the old kit
/// recovered that it would take down unless kept.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountKitReplacementDeviceSnapshot {
    pub device: String,
    pub label: String,
    pub keep: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountKitReplacementSnapshot {
    pub path: String,
    pub devices: Vec<AccountKitReplacementDeviceSnapshot>,
}

/// The account's plan summary, when the server sells plans.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountPlanSnapshot {
    pub name: String,
    pub usage: String,
    pub past_due: bool,
    pub paid: bool,
}

/// A workspace waiting to accept a device reset.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountResetWaitSnapshot {
    pub workspace: String,
    pub code: Option<String>,
    pub confirmed: bool,
    pub set_up_again: bool,
}

/// What a recovery with a kit shows before it goes on.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountRecoverySnapshot {
    pub changes: Vec<String>,
    pub members: Vec<String>,
    pub unverified: Vec<String>,
    pub devices: Vec<AccountLabeledDeviceSnapshot>,
}

/// Everything the signed-in account screens show.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountSignedInSnapshot {
    pub devices: Vec<AccountDeviceSnapshot>,
    pub alerts: Vec<AccountAlertSnapshot>,
    pub workspaces: Vec<AccountWorkspaceSnapshot>,
    pub requests: Vec<AccountRequestSnapshot>,
    pub approval: Option<AccountApprovalSnapshot>,
    pub removal: Option<AccountRemovalSnapshot>,
    pub sign_out: Option<AccountSignOutSnapshot>,
    pub kit: Option<AccountKitSnapshot>,
    pub kit_replacement: Option<AccountKitReplacementSnapshot>,
    pub downloading: Option<String>,
    pub offer_kit: bool,
    pub plan: Option<AccountPlanSnapshot>,
    pub reset_fingerprint: Option<String>,
    pub reset_waits: Vec<AccountResetWaitSnapshot>,
    pub reset_requests: Vec<AccountRequestSnapshot>,
    pub reset_approval: Option<AccountApprovalSnapshot>,
    pub added_members: Vec<String>,
    pub removed_changes: Vec<String>,
}

/// Where this device's account stands.
#[derive(Debug, Clone, uniffi::Enum)]
#[allow(
    clippy::large_enum_variant,
    reason = "UniFFI exposes owned records rather than boxed enum payloads"
)]
pub enum AccountPhaseSnapshot {
    SignedOut,
    SigningIn {
        user_code: String,
        verification_uri: String,
    },
    WaitingForApproval {
        fingerprint: String,
        code: Option<String>,
        confirmed: bool,
    },
    Recovering(AccountRecoverySnapshot),
    SignedIn(AccountSignedInSnapshot),
    ResetCode,
    KitLost,
    ChainStopped,
    Removed {
        by: String,
    },
    Retired {
        fingerprint: String,
    },
}

/// An invitation opened on this device.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountInvitationSnapshot {
    pub workspace: String,
    pub inviter: String,
    pub role: String,
    pub stage: String,
    pub fingerprint: Option<String>,
    pub code: Option<String>,
    pub confirmed: bool,
    pub downloading: Option<bool>,
}

/// What the Sync & Account screens show.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AccountSnapshot {
    pub server: String,
    pub server_problem: Option<String>,
    pub phase: AccountPhaseSnapshot,
    pub busy: bool,
    pub problem: Option<String>,
    pub can_retry: bool,
    pub reconnecting: bool,
    /// Whether this device holds an account that isn't connected yet.
    pub offline: bool,
    pub invitation: Option<AccountInvitationSnapshot>,
}

/// What you do on the account screens.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum AccountAction {
    SetServer { server: String },
    SignIn,
    CancelSignIn,
    Retry,
    ConfirmCode,
    Approve { index: u32 },
    ConfirmApproval,
    CancelApproval,
    Remove { device: String },
    ToggleKeep { device: String },
    ConfirmRemove,
    CancelRemove,
    EndSessions { device: String },
    RenameDevice { name: String },
    DismissKit,
    ExportKit { path: String },
    ConfirmExportKit,
    CancelExportKit,
    Recover { path: String, secret: String },
    ConfirmRecovery,
    OpenInvitation { link: String },
    AcceptInvitation,
    ConfirmInvitationCode,
    CancelInvitation,
    Download { workspace: String, folder: String },
    DownloadInvited { folder: String },
    CancelDownload,
    FolderNotEmpty,
    CheckChainAgain { account: String },
    StartReset,
    ConfirmReset { code: String },
    ConfirmResetWait { index: u32 },
    SetUpAfterReset { index: u32 },
    AcceptReset { index: u32 },
    ConfirmAcceptReset,
    CancelAcceptReset,
    SignOut,
    ConfirmSignOut,
    CancelSignOut,
    Upgrade,
    ManageBilling,
    DeleteAccount,
    KeepSynced { workspace: String },
}

/// One version of a conflicted file.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncConflictBranchSnapshot {
    pub label: String,
    pub device: String,
    pub counter: u64,
}

/// A file whose devices disagree, waiting for a choice.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncConflictSnapshot {
    pub rid: String,
    pub path: String,
    pub branches: Vec<SyncConflictBranchSnapshot>,
}

/// A note whose live edits stopped merging.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncStoppedNoteSnapshot {
    pub rid: String,
    pub path: String,
    pub outside: bool,
}

/// A local version held after the folder synced without its journal.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncHeldSnapshot {
    pub rid: String,
    pub path: String,
    /// Whether keeping it may share text from a restricted folder.
    pub copy: bool,
    /// What the row asks.
    pub line: String,
    pub choices: Vec<SyncHeldChoiceSnapshot>,
    /// The mark of what the row says, which goes back with the answer.
    pub shown: String,
}

/// One answer about a held version, and what its button says.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncHeldChoiceSnapshot {
    pub label: String,
    pub choice: HeldChoiceKind,
}

/// A folder whose files wait for confirmation.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncHeldRootSnapshot {
    /// The folder's path in the workspace, empty for the workspace folder.
    pub folder: String,
    /// The folder's name as the line shows it.
    pub shown_folder: String,
    pub files: Vec<String>,
    pub people: u32,
    /// The `.noura-domain` file to restore, when it was removed.
    pub restore: Option<String>,
    /// The line that says what waits and who would see the files.
    pub line: String,
    /// The button that syncs the files.
    pub sync_label: String,
    /// The button that puts the `.noura-domain` file back, when it can.
    pub restore_label: Option<String>,
}

/// A version an earlier journal kept for review.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncArchivedSnapshot {
    pub index: u32,
    pub path: String,
}

/// What a server restore did here.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncRestoreSnapshot {
    pub line: String,
    pub reset_devices: bool,
    pub set_up_again: bool,
    pub written_again: Vec<String>,
    pub to_review: Vec<String>,
}

/// A workspace of the account that an empty folder can download.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncWorkspaceOptionSnapshot {
    pub workspace: String,
    pub name: String,
}

/// What the open workspace's sync screen shows.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncSnapshot {
    pub phase: SyncPhase,
    pub pending: u32,
    pub conflicts: Vec<SyncConflictSnapshot>,
    pub stopped_notes: Vec<SyncStoppedNoteSnapshot>,
    pub text_reviews: Vec<String>,
    /// What the group of held versions says.
    pub held_title: String,
    pub held: Vec<SyncHeldSnapshot>,
    pub held_roots: Vec<SyncHeldRootSnapshot>,
    pub archived: Vec<SyncArchivedSnapshot>,
    pub unreadable: Vec<String>,
    pub removal_hold: bool,
    pub removal_over_limit: bool,
    pub ended: Option<String>,
    pub skipped: Vec<String>,
    pub attention: Option<String>,
    pub usage: Option<String>,
    pub over_quota: bool,
    pub over_plan: Option<String>,
    pub waiting_for_space: u32,
    pub deleted_away: Vec<String>,
    pub restore: Option<SyncRestoreSnapshot>,
    pub can_set_up_again: bool,
    pub can_delete_remote: bool,
    pub deleted: bool,
    pub deleting_synced_copy: bool,
    pub on_account: Vec<SyncWorkspaceOptionSnapshot>,
    pub last_error: Option<String>,
    pub last_success: Option<String>,
    /// Where sync stands, in the kernel's own words for the phone.
    pub standing_label: String,
    /// When sync last went through, while it stands still.
    pub last_synced: Option<String>,
    pub busy: bool,
}

/// What to keep of a held local version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum HeldChoiceKind {
    KeepLive,
    KeepMine,
    KeepBoth,
}

/// What you do on the Workspace sync screen.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum SyncAction {
    TurnOn,
    DownloadHere {
        workspace: String,
    },
    TurnOff,
    Pause,
    Resume,
    Choose {
        rid: String,
        device: String,
        counter: u64,
    },
    KeepLastGood {
        rid: String,
    },
    KeepHeld {
        rid: String,
        choice: HeldChoiceKind,
        /// The mark of the row you answered.
        shown: String,
    },
    ConfirmFolder {
        folder: String,
    },
    RestoreMarker {
        domain: String,
    },
    RestoreArchived {
        index: u32,
    },
    DiscardArchived {
        index: u32,
    },
    ConfirmDeletedAway {
        path: String,
    },
    KeepDeletedAway {
        path: String,
    },
    Connect,
    DismissRestore,
    ResetDevices,
    SetUpAgain,
    DeleteSyncedCopy,
}

/// A UTF-16 splice applied to a text-mode note.
#[derive(Debug, Clone, uniffi::Record)]
pub struct TextSpliceSnapshot {
    pub start: u32,
    pub removed: u32,
    pub inserted: String,
}

/// One selection range of a collaborator's cursor, in UTF-16 units.
#[derive(Debug, Clone, uniffi::Record)]
pub struct NoteCursorRangeSnapshot {
    pub anchor: u32,
    pub head: u32,
}

/// A collaborator's cursor in a text-mode note.
#[derive(Debug, Clone, uniffi::Record)]
pub struct NoteCursorSnapshot {
    pub device: String,
    pub color: u8,
    pub active: bool,
    pub selections: Vec<NoteCursorRangeSnapshot>,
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

// MARK: - Plugin views

/// Presentation hints for a date-picker or picker chip (`noura:plugin/controls@0.1.3`).
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginChipSnapshot {
    pub icon: Option<String>,
    pub detail: Option<String>,
    pub marks: Vec<String>,
}

/// A node of a checked plugin view, with its children.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginNodeSnapshot {
    pub id: String,
    pub kind: PluginNodeKindSnapshot,
    /// What a button is for, which picks its icon: `create`, `previous`,
    /// `next`, `more`, `repeat` or `plain`. None when the plugin said
    /// nothing about it.
    pub icon: Option<String>,
    /// Subtle icon beside a list item's due date or detail (`repeat`).
    pub item_icon: Option<String>,
    /// Leading icon, detail text, and trailing marks on a chip control.
    pub chip: Option<PluginChipSnapshot>,
    /// Panel node ID embedded inside this trigger's popover, if any.
    pub attached_popover: Option<String>,
    /// Whether this panel is embedded inside another control's popover and
    /// should be skipped during inline rendering.
    pub is_attached_panel: bool,
    /// Whether this panel's checkbox children draw as a horizontal pill strip.
    pub is_pill_strip: bool,
    pub children: Vec<PluginNodeSnapshot>,
}

/// A collaborator's avatar chip: text and optional palette color.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginAvatarSnapshot {
    pub text: Option<String>,
    pub color: Option<String>,
}

/// One table column.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginTableColumnSnapshot {
    pub id: String,
    pub title: String,
    pub sorted: Option<String>,
}

/// One option of a choice input.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginChoiceSnapshot {
    pub id: String,
    pub label: String,
}

/// What an input holds: `text`, `multiline`, `checkbox`, `choice`, `date`
/// or `dateTime`, with its value.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginInputValueSnapshot {
    pub kind: String,
    pub text: Option<String>,
    pub flag: Option<bool>,
    pub choice: Option<String>,
    pub date: Option<String>,
}

/// One option of a picker.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginPickerOptionSnapshot {
    pub id: String,
    pub label: String,
    pub color: Option<String>,
}

/// One option of a grouped picker.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginGroupedPickerOptionSnapshot {
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
}

/// One section of a grouped picker.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginGroupedPickerSectionSnapshot {
    pub heading: String,
    pub options: Vec<PluginGroupedPickerOptionSnapshot>,
}

/// The kind of a plugin view node.
#[derive(Debug, Clone, uniffi::Enum)]
#[allow(
    clippy::large_enum_variant,
    reason = "UniFFI exposes owned records rather than boxed enum payloads"
)]
pub enum PluginNodeKindSnapshot {
    /// Something this app has no way to draw yet, such as a graph.
    Unsupported,
    Panel {
        label: Option<String>,
    },
    Text {
        text: String,
    },
    Markdown {
        markdown: String,
    },
    Button {
        label: String,
    },
    List {
        label: String,
        reorder: bool,
        selected: Option<String>,
        opens_on_click: bool,
    },
    Item {
        label: String,
        detail: Option<String>,
        checked: Option<bool>,
        warning: Option<String>,
        color: Option<String>,
        avatar: Option<PluginAvatarSnapshot>,
        status_label: Option<String>,
        status_color: Option<String>,
    },
    VirtualList {
        label: String,
        rows: u32,
    },
    Table {
        label: String,
        columns: Vec<PluginTableColumnSnapshot>,
    },
    Row {
        cells: Vec<String>,
    },
    Form {
        label: String,
        submit: String,
        required: Vec<String>,
    },
    Input {
        label: String,
        value: PluginInputValueSnapshot,
        choices: Vec<PluginChoiceSnapshot>,
    },
    NameField {
        label: String,
        value: String,
    },
    Menu {
        label: String,
    },
    MenuItem {
        label: String,
        enabled: bool,
    },
    Separator,
    Board {
        label: String,
    },
    BoardColumn {
        label: String,
    },
    Card {
        label: String,
        detail: Option<String>,
    },
    Calendar {
        label: String,
        mode: String,
        date: String,
    },
    Entry {
        title: String,
        start: String,
        end: Option<String>,
        color: Option<String>,
    },
    Heading {
        text: String,
        level: String,
        detail: Option<String>,
        icon: Option<String>,
    },
    Empty {
        title: String,
        detail: Option<String>,
        icon: Option<String>,
    },
    Split {
        first_width: u32,
    },
    SidePanel {
        label: String,
        width: u32,
    },
    Avatar {
        avatar: PluginAvatarSnapshot,
    },
    Pill {
        label: String,
        avatar: Option<PluginAvatarSnapshot>,
        open: bool,
    },
    Editable {
        label: String,
        value: String,
        style: String,
        focus: bool,
        icon: Option<String>,
    },
    DatePicker {
        label: String,
        value: Option<String>,
    },
    Picker {
        label: String,
        options: Vec<PluginPickerOptionSnapshot>,
        chosen: Option<String>,
    },
    GroupedPicker {
        label: String,
        search: String,
        sections: Vec<PluginGroupedPickerSectionSnapshot>,
        chosen: Option<String>,
    },
    Conversation {
        label: String,
    },
    Message {
        author: String,
        label: String,
        text: String,
        detail: Option<String>,
        warning: Option<String>,
    },
    Activity {
        title: String,
        state: String,
    },
    Composer {
        label: String,
        value: String,
        send: String,
        stop: Option<String>,
    },
    Popover {
        label: String,
        anchor: String,
    },
    Column {
        width: u32,
    },
    Section {
        title: String,
        count: Option<u32>,
        open: Option<bool>,
    },
    LinkRow {
        title: String,
        subtitle: Option<String>,
        state: Option<String>,
        chip: Option<String>,
        detail: Option<String>,
    },
    Host {
        kind: PluginHostKindSnapshot,
    },
}

/// A part of a page the kernel draws itself.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum PluginHostKindSnapshot {
    Waiting,
    OrbCapabilities { orb_id: String },
    BrowserPane { run_id: String },
    RunLocation { run_id: String },
    ComposerLocation,
}

/// What a view snapshot holds: the checked tree or why it can't draw.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginViewSnapshot {
    pub root: Option<PluginNodeSnapshot>,
    pub error: Option<String>,
}

/// A page a running plugin adds to the rail.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginPageSnapshot {
    pub page_id: String,
    pub title: String,
    pub plugin_id: String,
}

/// A plugin's page in Settings.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginSettingsPageSnapshot {
    pub section_id: String,
    pub title: String,
    pub plugin_id: String,
}

/// A plugin's Inbox section and its view.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginInboxSectionSnapshot {
    pub plugin_id: String,
    pub section_id: String,
    pub title: String,
    pub view: PluginViewSnapshot,
}

/// One item row of a virtual list.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginRowSnapshot {
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
    pub checked: Option<bool>,
    pub warning: Option<String>,
    pub color: Option<String>,
    pub avatar: Option<PluginAvatarSnapshot>,
    pub status_label: Option<String>,
    pub status_color: Option<String>,
}

/// The rows fetched for a virtual list node.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginRowsSnapshot {
    pub rows: Vec<Option<PluginRowSnapshot>>,
    pub error: Option<String>,
}

/// Where a plugin view lives.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum PluginPlaceSnapshot {
    Page {
        page_id: String,
    },
    Sidebar {
        page_id: String,
    },
    Settings {
        section_id: String,
    },
    Inbox {
        plugin_id: String,
        section_id: String,
    },
    Panel {
        tab_id: u64,
    },
}

/// One value of a submitted form or composer.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PluginFieldSnapshot {
    pub node: String,
    pub value: PluginInputValueSnapshot,
}

/// Something you did in a plugin view.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum PluginEventSnapshot {
    Pressed {
        node: String,
    },
    Selected {
        node: String,
        item: String,
    },
    Activated {
        node: String,
        item: String,
    },
    Sorted {
        node: String,
        column: String,
    },
    Changed {
        node: String,
        value: PluginInputValueSnapshot,
    },
    Submitted {
        node: String,
        fields: Vec<PluginFieldSnapshot>,
    },
    Chosen {
        node: String,
    },
    Checked {
        node: String,
        item: String,
        checked: bool,
    },
    Named {
        node: String,
        name: String,
    },
    Cancelled {
        node: String,
    },
}

// MARK: - Orbs

/// A place a run starts or runs at.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OrbPlaceSnapshot {
    pub id: String,
    pub name: String,
}

/// A run row in Orbs Home or an Orb thread.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OrbRunRowSnapshot {
    pub id: String,
    pub orb: String,
    pub thread: String,
    pub title: String,
    pub status: String,
    pub status_label: String,
    pub step: Option<String>,
    pub place: Option<OrbPlaceSnapshot>,
    pub started: String,
    pub finished: Option<String>,
    pub changed_files: u32,
    pub sources: u32,
    pub duration: String,
    pub undone: bool,
}

/// One scheduled trigger of an Orb.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OrbScheduleSnapshot {
    pub orb: String,
    pub words: String,
    pub next: String,
    pub next_day: String,
    pub paused: bool,
    pub trigger: String,
}

/// A suggestion from `Orbs/Suggested.md`.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OrbSuggestionSnapshot {
    pub id: String,
    pub title: String,
    pub reason: String,
}

/// What Orbs Home shows.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OrbsHomeSnapshot {
    pub first_run: bool,
    pub needs_provider: bool,
    pub waiting: u32,
    pub places: Vec<OrbPlaceSnapshot>,
    pub running: Vec<OrbRunRowSnapshot>,
    pub done: Vec<OrbRunRowSnapshot>,
    pub scheduled: Vec<OrbScheduleSnapshot>,
    pub suggested: Vec<OrbSuggestionSnapshot>,
    pub suggested_more: bool,
    pub suggestion_problem: Option<String>,
    pub composer_place: OrbPlaceSnapshot,
}

/// One Orb in the workspace, including the default Orb.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OrbSummarySnapshot {
    pub id: String,
    pub title: String,
    pub revision: String,
    pub avatar: Option<String>,
    pub color: Option<String>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub state: String,
    pub thread: Option<String>,
    pub tools: Vec<String>,
    pub triggers: Vec<String>,
    pub problem: Option<String>,
    pub last_message_preview: Option<String>,
    pub last_activity_at: Option<String>,
    pub active_run_status: Option<String>,
    pub has_pending_approval: bool,
}

/// One message of a run's thread.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RunMessageSnapshot {
    pub id: String,
    pub author: String,
    pub text: String,
    pub detail: Option<String>,
    pub warning: Option<String>,
}

/// One tool call step of a run's thread.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RunStepSnapshot {
    pub id: String,
    pub words: String,
    pub icon: String,
    pub state: String,
    pub input: String,
    pub output: Option<String>,
    pub note: Option<String>,
    pub web: bool,
}

/// One item of a run's thread.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum RunThreadItemSnapshot {
    Message { message: RunMessageSnapshot },
    Step { step: RunStepSnapshot },
    Line { text: String },
    RunCard { row: OrbRunRowSnapshot },
}

/// One item of a run's plan.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RunPlanItemSnapshot {
    pub text: String,
    pub state: String,
}

/// One file a run changed.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RunFileChangeSnapshot {
    pub object: Option<String>,
    pub path: String,
    pub kind: String,
}

/// One page a run read or searched.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RunSourceSnapshot {
    pub title: String,
    pub url: String,
    pub host: String,
}

/// What a run view shows.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RunViewSnapshot {
    pub row: OrbRunRowSnapshot,
    pub thread: Vec<RunThreadItemSnapshot>,
    pub can_stop: bool,
    pub can_continue: bool,
    pub plan: Vec<RunPlanItemSnapshot>,
    pub plan_path: Option<String>,
    pub has_browser: bool,
    pub files: Vec<RunFileChangeSnapshot>,
    pub sources: Vec<RunSourceSnapshot>,
    pub can_undo: bool,
    pub undone: bool,
    pub kept: Vec<String>,
}

/// What an Orb capability panel shows.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OrbCapabilityPlaceSnapshot {
    pub id: String,
    pub name: String,
    pub current: bool,
}

/// The Orb review sheet for an Orb that waits for review.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OrbReviewChangeSnapshot {
    pub added: bool,
    pub words: String,
}

/// What an Orb's review sheet shows.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OrbReviewSnapshot {
    pub orb_id: String,
    pub title: String,
    pub avatar: Option<String>,
    pub color: Option<String>,
    pub because: String,
    pub changes: Vec<OrbReviewChangeSnapshot>,
}

/// What an Orb's capabilities panel shows.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OrbCapabilitiesSnapshot {
    pub orb_id: String,
    pub default: bool,
    pub runs_on: Vec<OrbCapabilityPlaceSnapshot>,
    pub ask_before_changes: bool,
    pub full_access: bool,
    /// Both switches as one choice, as a message box shows them.
    pub access: AccessLevelSnapshot,
}

/// How far an Orb, or Chat, goes before it asks you.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AccessLevelSnapshot {
    Ask,
    Auto,
    Full,
}

/// A file attached to a message you haven't sent.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ChatAttachmentSnapshot {
    pub id: String,
    pub name: String,
    pub is_image: bool,
    pub size: u64,
}

/// Decision a mobile client sends for a pending tool-call approval.
/// `Always` is intentionally excluded on mobile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ToolApprovalDecision {
    Once,
    Run,
    Deny,
}

/// A tool call waiting for the user's approval.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ToolApprovalSnapshot {
    pub run_id: String,
    pub chat_id: String,
    pub call_id: String,
    pub title: String,
    pub heading: String,
    pub orb: String,
    pub run_title: String,
    pub plugin_name: String,
    pub detail_lines: Vec<String>,
}

// MARK: - Members

#[derive(Debug, Clone, uniffi::Record)]
pub struct MemberSummarySnapshot {
    pub account: String,
    pub label: String,
    pub role: String,
    pub you: bool,
    pub roles: Vec<String>,
    pub removable: bool,
    pub transferable: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MemberInvitationSnapshot {
    pub invitation: String,
    pub label: String,
    pub role: String,
    pub status: String,
    pub sent_here: bool,
    pub returning: Option<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MemberRequestSnapshot {
    pub commit: String,
    pub label: String,
    pub fingerprint: String,
    pub returning: Option<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MemberApprovalSnapshot {
    pub fingerprint: String,
    pub code: Option<String>,
    pub returning: Option<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MemberFolderGrantSnapshot {
    pub account: String,
    pub label: String,
    pub removable: bool,
    pub may_hand_off: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MemberFolderCandidateSnapshot {
    pub account: String,
    pub label: String,
    pub returning: Option<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MemberFolderSnapshot {
    pub domain: String,
    pub label: String,
    pub grants: Vec<MemberFolderGrantSnapshot>,
    pub candidates: Vec<MemberFolderCandidateSnapshot>,
    pub deletable: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MemberMoveSnapshot {
    pub rid: String,
    pub label: String,
    /// The mark of what the row says, which goes back with the answer.
    pub shown: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MemberHeldSnapshot {
    pub folder: String,
    pub label: String,
    /// The mark of what the row says, which goes back with the answer.
    pub shown: String,
}

/// What the Members section shows.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MembersSnapshot {
    pub unavailable: Option<String>,
    pub you: Option<String>,
    pub members: Vec<MemberSummarySnapshot>,
    pub invitations: Vec<MemberInvitationSnapshot>,
    pub requests: Vec<MemberRequestSnapshot>,
    pub approval: Option<MemberApprovalSnapshot>,
    pub invite_roles: Vec<String>,
    pub may_leave: bool,
    pub may_restrict: bool,
    pub folders: Vec<MemberFolderSnapshot>,
    pub moves: Vec<MemberMoveSnapshot>,
    pub held: Vec<MemberHeldSnapshot>,
    pub moved_in: Option<String>,
    pub copy_link: Option<String>,
    pub notice: Option<String>,
    pub problem: Option<String>,
    pub busy: bool,
}

/// What you do in the Members section.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum MembersAction {
    Refresh,
    Invite {
        role: String,
        your_name: String,
    },
    CopyLink {
        invitation: String,
    },
    Copied,
    Revoke {
        invitation: String,
    },
    SetRole {
        account: String,
        role: String,
    },
    Remove {
        account: String,
    },
    TransferOwner {
        account: String,
    },
    Leave,
    Approve {
        commit: String,
    },
    ConfirmApproval,
    CancelApproval,
    Restrict {
        path: String,
    },
    Grant {
        domain: String,
        account: String,
        level: String,
    },
    TakeOff {
        domain: String,
        account: String,
    },
    HandOff {
        domain: String,
        account: String,
    },
    DeleteFolder {
        domain: String,
    },
    ConfirmMove {
        rid: String,
        /// The mark of the row you answered.
        shown: String,
    },
    ConfirmHeld {
        folder: String,
        /// The mark of the row you answered.
        shown: String,
    },
    DismissMovedIn,
}

/// One recorded run of an Orb.
#[derive(Debug, Clone, uniffi::Record)]
pub struct OrbRunSnapshot {
    pub id: String,
    pub orb: String,
    pub thread: String,
    pub title: Option<String>,
    pub started_by: String,
    pub trigger: Option<String>,
    pub status: String,
    pub status_label: String,
    pub started: String,
    pub finished: Option<String>,
    pub duration: String,
    pub place: Option<OrbPlaceSnapshot>,
    pub changed_files: u32,
    pub sources: u32,
    pub tool_calls: u32,
    pub error_code: Option<String>,
    pub quiet: bool,
}

/// Starter template for a newly created Orb.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum OrbTemplateKind {
    Blank,
    DailyBriefing,
}

/// A staged self-extension waiting for explicit user approval.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ProposalSnapshot {
    pub id: String,
    pub run_id: String,
    pub chat_id: String,
    pub path: String,
    pub kind: String,
    pub diff: String,
    pub since: String,
}

/// One AI provider the device can connect to with a key.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AiProviderChoiceSnapshot {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub default_model: String,
    pub endpoint: Option<String>,
    pub featured: bool,
    pub provider: Option<String>,
    pub connected: bool,
    /// Whether its chats' web searches go to it, and not to the keyless
    /// search services.
    pub searches_itself: bool,
}

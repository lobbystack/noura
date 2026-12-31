//! Product behavior and view state shared by every Noura client.
//!
//! This crate depends on no UI crate, so a mobile client can reuse it later.
//! Clients draw [`App`]'s view state and send it what people do. Each `App`
//! is one window, and the windows of one launch share the open workspace
//! and the update service. The workspace service opens workspaces and
//! keeps the recent list, the files service builds the file tree, the
//! editor sessions service keeps each note open in a tab and saves its
//! edits, and the update service keeps the app current. The app keeps each
//! workspace's windows with their tabs and open folders, its rail order,
//! the sidebar's layout, and the appearance, text size, line width and
//! zoom, in this device's app data. One command registry feeds the key
//! handling, the command palette, the native menus and the shortcuts
//! list. Settings lists its sections from one list that later areas
//! extend. The plugins service installs plugins from folders and the ones
//! that ship with Noura, keeps this device's approvals, turns plugins on
//! and off per workspace and runs them through `plugin-host`, each on a
//! thread of its own. [`AgentWorkspace`] gives an AI tool outside Noura,
//! through MCP, the same search, file rules and plugin tools, beside the
//! app on the same app data.

pub mod account;
mod agent;
mod ai;
mod app;
mod authorship;
pub use authorship::Author;
pub mod approvals;
mod calendar_grid;
mod commands;
mod diagnostics;
mod error;
mod files;
pub mod folder_sync;
pub mod gallery_previews;
pub mod grants;
pub mod graph;
pub mod i18n;
mod ignored;
mod image_density;
mod inbox;
mod items;
mod keys;
mod layers;
mod layout;
mod link_report;
mod links;
mod login;
mod mcp_setup;
pub mod members;
mod menus;
mod moved;
mod notes;
mod objects;
mod onboarding;
mod operations;
mod page_kind;
#[cfg(feature = "test-hooks")]
mod patience;
mod pdf;
mod pdf_embed;
mod pdf_links;
mod pdf_selection;
mod plugin_inputs;
mod plugin_lines;
mod plugin_objects;
mod plugins;
mod preferences;
mod problems;
mod quick_open;
mod rail;
mod recents;
mod reminders;
mod remote_images;
mod search;
mod session;
mod settings;
pub mod shares;
mod side_files;
mod speech_kernel;
mod store;
pub mod sync;
mod system;
mod tabs;
pub mod text_bridge;
mod updates;
mod view_state;
mod viewers;
mod watch;
mod workspace;
mod writes;

pub use agent::AgentWorkspace;
pub use ai::AnsweredChoice;
pub use ai::attachments::{ChatAttachment, MAX_ATTACHMENTS};
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub use ai::browser::{AiBrowserWait, BrowserHost, BrowserNeed, MakePages};
pub use ai::browser_pane::{
    BrowserControl, BrowserPane, BrowserWait, PaneButton, PaneController, PaneFrame, PaneInput,
    PaneKey, PaneMouse, PaneSession, PaneSnapshot, page_id as browser_pane_page_id,
};
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub use ai::commands::{
    CommandHost, MAX_OUTPUT as COMMAND_OUTPUT_LIMIT, MakeSandbox,
    YIELD_AFTER as COMMAND_YIELD_AFTER,
};
pub use ai::mcp::{
    McpProblem, McpServerConfig, McpServerTool, McpState, McpToolSummary, McpTransport,
    saving::{McpSave, McpSaving, McpServerRow},
    setup::{AUTHORIZATION, McpDraft, McpDraftKey},
};
pub use ai::notices::{FinishedRun, NoticeTarget, OrbNotice, finished_notice, waiting_notice};
pub use ai::orbs::panel::{
    ANYWHERE as RUNS_ANYWHERE, AccessLevel, CapabilityChoice, OrbCapabilities, OrbConnector,
    OrbRoutine, RunsOnPlace,
};
pub use ai::prompt::{RULES as AI_PROMPT_RULES, Rule as AiPromptRule};
pub use ai::proposals::SelfExtensionProposal;
#[cfg(feature = "test-hooks")]
pub use ai::run::machine::RunState;
pub use ai::skills::SkillRow;
pub use ai::waiting::{OrbBadge, RunRef, WaitingItem, WaitingKind, WaitingScope};
pub use ai::{
    AiCatalogEffort, AiCatalogModel, AiCatalogProvider, AiKeyTry, AiKeyTryState, AiProviderChoice,
    AiProviderInput, AiProviderModel, AiProviderRow, AiQuestion, AiToolDetail, AiToolPrompt,
    ChangeKindView, DEFAULT_CONTEXT_WINDOW, ExecutorKind, ExecutorPresence, FileChange,
    LmStudioModelsState, LmStudioModelsStatus, MODEL_LIST_URL, MoveFacts, MoveMenu, NEW_CHAT_TITLE,
    OrbTemplate, OrbsHome, PlaceUnavailable, PlanItemView, PlanState, RunAuthor, RunLocation,
    RunMessage, RunPlace, RunRow, RunSource, RunStep, RunStepState, RunView, ScheduleRow,
    StuckReason, Suggestion, ThreadItem, WebSearchRow, ai_provider_catalog,
    chatgpt::{CHATGPT_PLANS_NEEDED, CHATGPT_USAGE_URL, ChatGptStatus},
    copy::{PluginWords, StepIcon, short_title, shorten},
    executor_presence_rid,
    run::budgets::AiWaitingRun,
};
#[cfg(feature = "test-hooks")]
pub use ai::{AiRunStop, AiToolGate, TestPlace, estimate_tokens, trigger_run_id};
pub use ai::{
    LeaseError, LeaseSite, LeaseTransport, RunBlobError, RunBlobSite, RunBlobTransport, copy,
    step_detail,
};
pub use app::{
    App, Change, CreateAction, CreateIcon, DragOut, EMPTY_COMMANDS, GROUP_LIMIT, IgnoredFiles,
    LinkedNote, Notice, NoticeKind, Origin, Palette, PaletteGroup, PaletteItem, PaletteStatus,
    PluginPlace, RailBadge, Rename, Screen, SearchScope, TRAY_OPEN, TRAY_OPEN_LABEL, TRAY_RUNNING,
    TRAY_STOP_ALL, TRAY_STOP_ALL_LABEL, TRAY_WAITING, TrayAnswer, TrayEntry, TrayMenu,
    UnsavedPrompt, WaitingAction, names_object, tray_open_label, tray_running_label,
    tray_stop_all_label, tray_waiting_label,
};
pub use app::{
    FirstSpeechModel, SPEECH_LANGUAGES, ShortcutStatus, SpeechModelFilter, SpeechModelRow,
    SpeechModelSection, SpeechModelsPage, SpeechShortcut, StepPlugin, speech_language_name,
};
pub use calendar_grid::{EntryMove, GridDay, GridEntry, Segment, Shift, Span, grid_days, lay_out};
pub use commands::{
    Area, Command, CommandSource, Overlay, ShortcutEntry, ShortcutGroup, command_id,
};
pub use diagnostics::{LOG_FILE, log_folder, startup_report};
pub use error::AppError;
pub use files::{
    DropSpot, EntryKind, FileTree, OpenedFile, SPRING_OPEN_DELAY, TYPE_AHEAD_TIMEOUT, TreeAction,
    TreeKey, TreeRow,
};
pub use gallery_previews::GalleryPreview;
pub use inbox::{
    Attention, FileKind, FileLink, GALLERY_NOTES, Inbox, InboxSection, LinkAction, RECENT_NOTES,
    RecentGroup, RecentNote, TimeBucket, extract_preview,
};
pub use items::{Item, NoteChanges};
pub use keys::{Key, KeyPress, Shortcut};
pub use layers::Layer;
pub use layout::{
    FILES_SECTION, Layout, SIDE_PANEL_DEFAULT_WIDTH, SIDE_PANEL_MAX_WIDTH, SIDE_PANEL_MIN_WIDTH,
    SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH, WINDOW_DEFAULT_SIZE, WINDOW_MAX_SIZE, WINDOW_MIN_SIZE,
    clamped_window_size, saved_window_size,
};
pub use link_report::{
    IncomingLink, LinkingFile, MentioningFile, MentioningFiles, OutgoingLink, SNIPPET_CHARS,
    Snippet, UnlinkedMention, snippet,
};
pub use links::{
    CHAT_MENTION_LIMIT, ChatMention, EMBED_PREVIEW_CHARS, IMAGE_EXTENSIONS, ImageVersion,
    LINK_SUGGESTION_LIMIT, LinkSuggestion, MAX_IMAGE_BYTES, MessageFile, NoteEmbed, NoteEmbedState,
    NoteImage, NoteLinks, NoteSections, body_links, is_external_link, is_image, is_remote_image,
};
pub use local_core::AiKeyState;
pub use local_core::LinkPlace;
pub use local_core::chatgpt::ChatGptEndpoints;
/// A stand-in for OpenAI's sign-in and Responses API, for
/// [`App::set_chatgpt_endpoints`].
#[cfg(feature = "test-hooks")]
pub use local_core::chatgpt_fake;
pub use local_core::{
    AI_PROVIDER_KINDS, AiStreamer, CredentialStore, CredentialVault, LM_STUDIO_DEFAULT_ENDPOINT,
    LM_STUDIO_KIND, MemoryCredentials, MemorySecrets, MemoryVault, Profile, ProfileKeys,
    RemoteImage, ServiceKind, SyncCredentials, app_data_is_refused, default_app_data_dir,
    normalize_lm_studio_endpoint, package_family_name, validate_lm_studio_endpoint,
};
#[cfg(feature = "test-hooks")]
pub use local_core::{WatchFault, limit_watch_start_wait};
pub use speech_kernel::{
    GlobalShortcut, MenuBarItems, NoNotifier, NoPaste, NotificationChosen, Notifier, SpeechDevices,
    SystemNotification,
};
/// The Orb plain chats belong to, by which a chat you're starting goes.
pub use workspace_format::orb::DEFAULT_ORB_ID;
pub use workspace_format::orb::Limit as AiRunLimit;

/// What a client passes to [`App::set_ai_client`] talks to providers in
/// these terms. Noura uses `genai`'s client unless a client sets another,
/// as tests do with a fake provider.
#[cfg(feature = "test-hooks")]
pub mod ai_client {
    pub use local_core::{
        AiContentPart, AiKeyCheck, AiProviderConfig, AiProviderEventStream, AiProviderStreamEvent,
        AiStopReason, AiStreamer, AiToolCall, AiTransportMessage, AiUsage, CoreError,
        ErrorCategory, ResolvedAiStreamRequest, Result,
    };
}

/// The skills of a workspace as a run sees them, for tests of several
/// devices that share one through sync without an app each.
#[cfg(feature = "test-hooks")]
#[allow(
    clippy::result_large_err,
    reason = "CoreError is the engine's structured error, as in the functions these wrap"
)]
pub mod skills {
    use local_core::{CoreError, WorkspaceEngine};

    /// The skills a run's prompt lists in `engine`'s workspace, by name.
    pub fn in_runs(engine: &WorkspaceEngine) -> Vec<String> {
        crate::ai::skills::turned_on(engine)
            .into_iter()
            .map(|line| line.name)
            .collect()
    }

    /// The Skills list of `engine`'s workspace.
    pub fn rows(engine: &WorkspaceEngine) -> Result<Vec<crate::SkillRow>, CoreError> {
        crate::ai::skills::rows(engine)
    }

    /// Turns the skill `name` on or off, as its switch does.
    pub fn set_on(engine: &WorkspaceEngine, name: &str, on: bool) -> Result<(), CoreError> {
        crate::ai::skills::set_on(engine, name, on)
    }
}

/// What a client passes to [`App::set_web_client`] searches the web and
/// reads pages in these terms. Noura uses the live web unless a client
/// sets another, as tests do with a fake web provider.
#[cfg(feature = "test-hooks")]
pub mod web_client {
    pub use local_core::{
        KeylessPool, KeylessService, LiveWeb, LiveWebClient, NativeSearch, NativeSearchApi,
        OfflineWebClient, WebAccessFuture, WebAccessProvider, WebClient, WebFetchRequest,
        WebFetchResponse, WebSearchRequest, WebSearchResponse, WebSearchResult,
    };
}
pub use image_density::points_per_pixel;
pub use login::{LoginItem, NoLoginItem, OpenAtLogin};
pub use mcp_setup::{MCP_TEST_WAIT, McpProbe, McpSetup, McpTest};
pub use menus::{Menu, MenuItem, MenuName, SystemItem};
pub use moved::{relocate_folders, relocate_to};
pub use notes::{
    ConflictChoice, NoteConflict, NoteSession, NoteSync, SAVE_AT_LEAST_EVERY, SAVE_PAUSE,
    SaveProblem,
};
/// A note's save as events and effects, for tests that drive a
/// [`NoteSession`] through its phases without an app.
#[cfg(feature = "test-hooks")]
pub mod note_save {
    pub use crate::notes::{ReadFor, SaveEffect, SaveEvent, Write, Written};
}
pub use ai::ExecutorRole;
pub use ai::orbs::{CHAT_PLUGIN, ORBS_PLUGIN};
pub use local_core::DEFAULT_PLUGINS;
pub use objects::ObjectRef;
pub use onboarding::{FolderKind, NewPlace, Onboarding, OnboardingStep};
pub use operations::Imported;
pub use page_kind::PageKind;
#[cfg(feature = "test-hooks")]
pub use patience::patience;
pub use pdf::{
    EMBED_WIDTH, EmbedProblem, MAX_PDF_BYTES, MAX_THUMBNAILS, MAX_TILE_BYTES, PAGE_GAP, PdfArea,
    PdfHighlight, PdfJump, PdfMatch, PdfOutlineRow, PdfPicture, PdfSearch, PdfState, PdfTile,
    PdfTileKey, PdfView, PdfZoom, THUMBNAIL_MAX_HEIGHT, THUMBNAIL_WIDTH, TILE_HEIGHT, TILE_WIDTH,
    ZOOM_STEPS,
};
#[cfg(feature = "test-hooks")]
pub use pdf::{PdfDrawFailure, PdfRenderHold, PdfTileHold};
pub use pdf_embed::{MAX_EMBED_TILE_BYTES, PdfEmbedArea, PdfEmbedState, PdfEmbedViewer};
pub use pdf_links::{PdfDestination, PdfLink, PdfLinkTarget, PdfOutlineItem, PdfPageStep};
pub use plugin_host::PinnedArchive;
/// A stand-in for GitHub's release servers, for
/// [`App::set_plugin_release_transport`].
#[cfg(feature = "test-hooks")]
pub use plugin_host::fake_github;
pub use plugin_host::{
    ActivityState, AiChatRun, AiEffort, AiEffortLevel, AiModel, AiModelLevels, AiOrb, AiOrbChanges,
    AiOrbRun, AiOrbRunStatus, AiOrbStart, AiOrbState, Avatar as PluginAvatar, ButtonIcon,
    CalendarMode, Check as PluginCheck, ChipIcon, ChipStyle, Choice, Color as PluginColor, Column,
    ColumnPress, EditableStyle, Event as PluginEvent, Field, Grant, GroupedPickerOption,
    HeadingLevel, HostKind, Icon as PluginIcon, ItemIcon, ItemStatus, MessageAuthor,
    Move as PluginMove, Naming as PluginNaming, PageIcon, PickerOption, PickerSection,
    Platform as PluginPlatform, Reminder, ReminderAction, SortOrder, Submission, Target,
    Value as InputValue, View, ViewControls, ViewKind, ViewNode, VirtualRow, keys_from_label,
    keys_label,
};
pub use plugin_inputs::{date_time_fields, date_time_value, date_value};
pub use plugin_lines::plugin_line;
pub use plugins::{
    CapabilityLine, DOWNLOADED_PLUGINS, DownloadProblem, PluginAction, PluginDownload,
    PluginDownloads, PluginFrame, PluginInstall, PluginRow, PluginSource, PluginTool, PluginView,
    SHIPPED_PLUGINS, ShippedProblem, UpdateCheck, check_downloaded_plugins, check_shipped_plugins,
    noura_plugins, shipped_plugin_platforms, typed_over,
};
#[cfg(feature = "test-hooks")]
pub use plugins::{HeldPlugins, PluginWork};
pub use preferences::{
    ACTUAL_SIZE, Appearance, EditorFont, LanguageChoice, LineWidth, Preferences, TextSize,
    ZOOM_LEVELS,
};
pub use problems::Problem;
pub use quick_open::QuickOpenMatch;
pub use rail::{CHAT_PAGE, FILES_PAGE, ORBS_PAGE, Page};
pub use recents::{RECENT_LIMIT, RecentWorkspace};
pub use remote_images::RemoteImageState;
pub use search::{SEARCH_LIMIT, SEARCH_PAGE, SearchHit, SearchQuery, SearchState};
pub use settings::DICTATION_PLUGIN;
pub use settings::{
    ABOUT_LINKS, AI_SETTINGS_PLUGINS, AboutLink, LICENSE, Settings, SettingsGroup, SettingsSection,
    THIRD_PARTY_LICENSES, VERSION, about_link_title_in, section_title_in, settings_section,
};
pub use side_files::SideFileRow;
pub use speech::signals::{DictationSound, SoundVoice};
pub use system::{
    ClipboardImage, NoSystem, Platform, System, move_to_system_trash, user_documents, user_home,
};
pub use tabs::{OpenAs, Tab, TabContent, TabId, TabPlace, ViewPlace};
pub use updates::{
    FIRST_UPDATE_CHECK, PendingUpdate, UPDATE_CHECK_INTERVAL, UpdateError, UpdateErrorKind,
    UpdateSource, UpdateStatus, Updates,
};
pub use view_state::NewNoteLocation;
pub use viewers::{IMAGE_ZOOM_STEPS, ImageScroll, ImageState, ImageView, ImageZoom, opens_in_tab};
pub use watch::Rescans;
pub use workspace::{Workspace, WorkspaceMark, WorkspaceService, workspace_mark};
pub use writes::{PendingWork, PendingWrite, PendingWrites, WriteFailure};

/// Whether this process runs the collaboration sandbox: it compiles the
/// pinned guest and has it write a note's first document. Each package's
/// smoke run checks this, since the system decides whether a process may
/// run the code Wasmtime compiles.
pub fn check_collab_sandbox() -> Result<(), String> {
    let sandbox = collab_sandbox::Sandbox::new(collab_sandbox::Backend::default_for_host())
        .map_err(|error| error.to_string())?;
    sandbox
        .first_document("Noura")
        .map(drop)
        .map_err(|error| error.to_string())
}

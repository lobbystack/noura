#![allow(
    clippy::result_large_err,
    reason = "CoreError is a deliberately structured, serializable IPC error; errors are exceptional paths"
)]

mod ai;
mod app_data;
mod chat;
pub mod credentials;
mod device_keychain;
#[cfg(any(test, feature = "durability-probe"))]
pub mod durability_probe;
mod durable_settings;
pub mod egress_proxy;
mod engine;
mod error;
mod index;
mod markdown;
mod model;
mod path;
pub mod profile;
mod remote_images;
mod sync_names;
mod text_files;
pub use remote_images::{
    MAX_REMOTE_IMAGE_BYTES, MAX_REMOTE_IMAGE_REDIRECTS, REMOTE_IMAGE_TIMEOUT, RemoteImage,
    RemoteImageFetcher,
};
pub use text_files::is_plain_text_path;
mod watcher;
mod web_access;
mod web_search;

pub use ai::*;
pub use app_data::{app_data_is_refused, default_app_data_dir, package_family_name};
pub use chat::*;
pub use credentials::{
    CredentialStore, CredentialVault, MemoryCredentials, MemorySecrets, MemoryVault,
    MigrationOutcome, NoCredentials, ServiceKind, SyncCredentials, SystemCredentials, SystemVault,
    service,
};
pub use device_keychain::{DEVICE_SERVICE, DeviceKeychain};
pub use durable_settings::write as write_device_settings;
#[cfg(any(test, feature = "test-hooks"))]
pub use engine::ChatRecoveryPoint;
pub use engine::{
    AuthorRecord, Backlink, ChangeCounts, ConflictResolution, CreateObjectInput, DEFAULT_PLUGINS,
    EntryListing, ImportResult, KeptFile, LinkMention, LinkPlace, MAX_LINK_READ_BYTES,
    MAX_UNLINKED_MENTION_SOURCES, ManifestUpdateInput, ObjectPatch, OutgoingLink,
    PATH_NOT_WRITABLE, Person, ProposalKind, RawConflictResolveInput, RawConflictResolveResult,
    RawMarkdownRead, RawRestoreInput, RawSaveInput, RawSaveResult, RestrictedFile, RestrictedFiles,
    RestrictedObject, RunScopeGuard, SkipReason, SkippedEntry, SyncedEntry, SyncedExpect,
    SyncedFile, SyncedListing, SystemTrash, TextWritten, TrustedPaths, UNDO_FOLDER, UNDO_KEPT_FOR,
    UNDO_MAX_BYTES, UndoReport, UnlinkedMention, UnlinkedMentions, WatchPoll, WorkCounts,
    WorkspaceEngine, agent_path_refusal, is_online_only, os_trash,
};
pub use engine::{ChatFile, ChatFileSource, ConsentFile, MAX_CHAT_FILE_BYTES, PluginSettingsFile};
pub use engine::{
    Covered, HERE_FILE, Kept, Loose, Source, WHOLE_FOLDER, WaitingText, merge_sources,
};
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub use engine::{
    HeldChange, HoldReason, MAX_WRITE_BACK_BYTES, Reach, RefusedChange, StageScope, WriteBack,
    WrittenBack,
};
pub use engine::{LinkGraph, LinkedFile};
#[cfg(any(test, feature = "test-hooks"))]
pub use engine::{RewriteWaitHook, StandIn};
pub use error::{CoreError, ErrorCategory, Result};
pub use index::{
    FileStamp, IdentityConflict, IndexStore, ObjectFilter, ObjectSummary, ObjectSummaryQuery,
    PropertyValue, RecentFileSummary, RecentNoteSummary, SearchInput, SearchResult,
};
pub use markdown::{ParsedMarkdown, parse_markdown, serialize_object, serialize_object_over};
pub use model::*;
pub use profile::{PREVIOUS_PROFILE_FILE, PROFILE_FILE, Profile, ProfileKeys};
pub use watcher::WatchCoordinator;
#[cfg(any(test, feature = "test-hooks"))]
pub use watcher::WatchFault;
#[cfg(feature = "test-hooks")]
pub use watcher::limit_watch_start_wait;
pub use web_access::*;
#[cfg(any(test, feature = "test-hooks"))]
pub use web_search::OfflineWebClient;
pub use web_search::{LiveWebClient, WEB_SEARCH_PROVIDER, WebClient, WebFoundation};
pub use workspace_format::merge::merge_text;
pub use workspace_format::{
    MAX_FILE_NAME_CHARS, WORKSPACE_MANIFEST_PATH, WorkspaceManifest, WorkspaceObject,
    frontmatter_end, normalize_file_name, title_from_path, valid_object_id, valid_object_type,
};

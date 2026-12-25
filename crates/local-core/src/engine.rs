use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs::{File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::UNIX_EPOCH,
};

use fs2::FileExt;
use ignore::{WalkBuilder, gitignore::GitignoreBuilder};
use serde::{Deserialize, Serialize};

use crate::{
    AppendChatContextSummaryInput, AppendChatToolResultInput, AppendChatUserMessageInput,
    BeginChatAssistantInput, BeginChatToolCallInput, ChangeChatRetentionInput, Chat, ChatMessage,
    ChatMessageKind, ChatMessageStatus, ChatRead, ChatRetention, CoreError, CoreEvent, CoreWarning,
    CreateChatInput, ErrorCategory, EventSource, FileStamp, FinishChatAssistantInput,
    FinishChatToolCallInput, GiveChatMessageInput, IndexStatus, IndexStore, MutationResult,
    ParseStatus, ParsedMarkdown, RenameChatInput, Result, SearchInput, SearchResult,
    WORKSPACE_MANIFEST_PATH, WatchCoordinator, WorkspaceEntry, WorkspaceEntryKind,
    WorkspaceManifest, WorkspaceObject, WorkspacePhase, WorkspaceState, markdown, new_object_id,
    now_rfc3339, parse_chat, parse_chat_message, path::resolve_for_write, serialize_chat,
    serialize_chat_message, valid_object_id, valid_object_type, validate_retention,
};

mod activity;
mod agent_writes;
mod authorship;
mod chat_files;
mod chat_journal;
mod chats;
mod consent;
mod copy;
mod durable;
mod file_ids;
mod files;
mod graph;
mod here;
mod import;
mod kept;
mod links;
mod manifest;
mod objects;
mod outside_check;
mod own_writes;
mod plugin_settings;
mod raw_markdown;
mod reconcile;
mod typed_links;
#[cfg(any(test, feature = "test-hooks"))]
pub use reconcile::RewriteWaitHook;
#[cfg(test)]
mod scale;
mod scan;
mod search;
#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod stage;
mod synced;
mod trash;
mod trusted_paths;

pub use authorship::{AuthorRecord, Person, RestrictedObject};
use chat_journal::*;
use chats::FailedChatRecovery;
use durable::*;
use manifest::*;
use objects::*;
use own_writes::OwnWrites;
use raw_markdown::*;
use scan::*;

pub use activity::{RunScopeGuard, UNDO_FOLDER, UNDO_KEPT_FOR, UNDO_MAX_BYTES, UndoReport};
pub use agent_writes::{PATH_NOT_WRITABLE, ProposalKind, TextWritten, agent_path_refusal};
pub use chat_files::{ChatFile, ChatFileSource, MAX_CHAT_FILE_BYTES};
#[cfg(any(test, feature = "test-hooks"))]
pub use chat_journal::ChatRecoveryPoint;
pub use consent::ConsentFile;
#[cfg(any(test, feature = "test-hooks"))]
pub use file_ids::StandIn;
pub use graph::{LinkGraph, LinkedFile};
pub use here::{Covered, HERE_FILE, Kept, Loose, Source, WHOLE_FOLDER, merge_sources};
pub use import::ImportResult;
pub use kept::EntryListing;
pub use links::{
    Backlink, LinkMention, LinkPlace, MAX_LINK_READ_BYTES, MAX_UNLINKED_MENTION_SOURCES,
    OutgoingLink, UnlinkedMention, UnlinkedMentions,
};
pub use manifest::ManifestUpdateInput;
pub use objects::{CreateObjectInput, ObjectPatch};
pub use plugin_settings::PluginSettingsFile;
pub use raw_markdown::{
    ConflictResolution, RawConflictResolveInput, RawConflictResolveResult, RawMarkdownRead,
    RawRestoreInput, RawSaveInput, RawSaveResult,
};
pub(crate) use scan::ensure_downloaded;
pub use scan::is_online_only;
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub use stage::{
    HeldChange, HoldReason, MAX_WRITE_BACK_BYTES, Reach, RefusedChange, StageScope, WriteBack,
    WrittenBack,
};
pub use synced::{SkipReason, SkippedEntry, SyncedEntry, SyncedExpect, SyncedFile, SyncedListing};
pub use trash::{SystemTrash, os_trash};
pub use trusted_paths::TrustedPaths;

/// What [`IndexStore::change_stamp`] returns.
type IndexStamp = (u64, u64, i64);

pub struct WorkspaceEngine {
    root: PathBuf,
    manifest: std::sync::RwLock<WorkspaceManifest>,
    index_path: PathBuf,
    index: Arc<Mutex<IndexStore>>,
    lock_path: PathBuf,
    event_sender: tokio::sync::broadcast::Sender<CoreEvent>,
    watcher: WatchCoordinator,
    /// The changes this engine made recently. Shared with the watcher
    /// thread so our own writes do not mark the index dirty.
    self_writes: Arc<Mutex<OwnWrites>>,
    /// Set when the index may miss changes anywhere, as when an index
    /// update failed, and cleared when a workspace walk starts. Reads skip
    /// the walk while it and `watched` stay clear.
    dirty: Arc<AtomicBool>,
    /// Where sync moved files lately, by local path, oldest first.
    synced_moves: Mutex<Vec<(std::time::Instant, String, String)>>,
    /// Set by the watcher thread when a visible path changes, and cleared
    /// when a walk starts or a poll takes the watcher's reports.
    watched: Arc<AtomicBool>,
    /// The files the index last found malformed whose object left the
    /// index then, by path, with the object's type. Another app that
    /// rewrites a file in place leaves it malformed for a moment, empty or
    /// with its frontmatter cut off, and the index can read it then.
    /// [`Self::list_objects`] reads these files again, so their objects
    /// list before the watcher reports the rest of the write. Changed only
    /// under the index lock.
    malformed_objects: Mutex<HashMap<String, String>>,
    /// How many walks and watcher reports that found the index stale are
    /// under way, since they clear the marks above when they start.
    catching_up: AtomicU64,
    /// The last listing of the whole workspace, and what changed since.
    kept_listing: Mutex<kept::KeptListing>,
    /// Changes a walk found that no event announced.
    unannounced_changes: AtomicU64,
    /// The work this engine did, for the log and for tests.
    work: Work,
    /// What the walks found beyond the index itself.
    scan_state: Mutex<ScanState>,
    /// The workspace's ignore patterns, compiled, with the list they came
    /// from.
    ignores: Mutex<Option<(Vec<String>, Arc<ignore::gitignore::Gitignore>)>>,
    /// The link targets the index last listed, with its change stamp then.
    link_targets: Mutex<Option<(IndexStamp, Arc<workspace_format::links::LinkTargets>)>>,
    /// The same for the workspace's files of every kind.
    file_targets: Mutex<Option<(IndexStamp, Arc<workspace_format::links::LinkTargets>)>>,
    /// Held while files and their index entries change: by every write
    /// through [`Self::write_lock`], from its disk change to its index
    /// update and event, and by every walk that lists the workspace or
    /// changes the index. A walk then never finds one of our writes on
    /// disk before the index has it, and never indexes it as another
    /// app's. Reentrant, because some writes reconcile while they hold it.
    change_gate: parking_lot::ReentrantMutex<()>,
    /// The chat intents the last replay couldn't finish.
    stuck_chat_mutations: Mutex<Vec<StuckChatMutation>>,
    /// The chats whose last recovery failed, so a read doesn't walk the
    /// workspace for each retry.
    failed_chat_recoveries: Mutex<HashMap<String, FailedChatRecovery>>,
    #[cfg(any(test, feature = "test-hooks"))]
    chat_recovery_probe: ChatRecoveryProbe,
    #[cfg(any(test, feature = "test-hooks"))]
    watch_polls: reconcile::WatchPolls,
    /// File changes announced so far, by who made them. Unlike the event
    /// channel these never drop a change, however many arrive at once.
    own_changes: AtomicU64,
    outside_changes: AtomicU64,
    chat_mutation_fault: Mutex<Option<ChatMutationFault>>,
    system_trash: std::sync::RwLock<Option<SystemTrash>>,
    /// Moves whose links Noura hasn't followed yet, from and to.
    moved_links: Mutex<Vec<(String, String)>>,
    /// The type each reference property leads to, from the schemas plugins
    /// registered.
    typed_links: typed_links::TypedLinks,
    /// The files whose links to a moved file Noura couldn't update, with
    /// the link they still hold.
    stale_links: Mutex<std::collections::BTreeMap<String, links::StaleLink>>,
    /// Test hook: runs before each link rewrite writes its file.
    #[cfg(any(test, feature = "test-hooks"))]
    link_rewrite_hook: Mutex<Option<links::LinkRewriteHook>>,
    /// Test hook: runs when a read waits out another app's rewrite.
    #[cfg(any(test, feature = "test-hooks"))]
    rewrite_wait_hook: Mutex<Option<reconcile::RewriteWaitHook>>,
    /// The run whose tool call each thread is running, whose changes the
    /// engine logs before it makes them.
    run_scopes: Mutex<HashMap<std::thread::ThreadId, activity::RunScope>>,
    /// Run records whose last write the index couldn't record, by path.
    stale_records: Mutex<HashSet<String>>,
    /// Test hook: the steps after which an undo stops, and those taken.
    #[cfg(any(test, feature = "test-hooks"))]
    undo_fault: Mutex<Option<(usize, usize)>>,
    /// Steps a write-back may take before a test stops it.
    #[cfg(any(test, feature = "test-hooks"))]
    write_back_fault: Mutex<Option<(usize, usize)>>,
    /// Test hook: how many changes runs logged.
    #[cfg(any(test, feature = "test-hooks"))]
    run_changes_logged: AtomicU64,
    /// Whether sync maps canonical paths to Windows-safe local aliases.
    /// Production builds follow the target; test hooks can force the
    /// mapping to exercise it on another platform.
    #[cfg(any(test, feature = "test-hooks"))]
    windows_sync_names: AtomicBool,
    /// What sync reads of the operating system's file IDs.
    file_ids: file_ids::FileIds,
    /// Who last wrote each file, from the sync journal.
    authorship: Mutex<authorship::AuthorshipState>,
    /// Held while a mark of what stays on this computer changes.
    here: Mutex<()>,
    /// Whether the files name a restricted folder, looked up once while sync
    /// hasn't said who reads what.
    found_domains: std::sync::OnceLock<bool>,
    /// The revisions this engine wrote while a command worked in the
    /// workspace itself, by path.
    own_revisions: Mutex<HashMap<String, String>>,
    notes_own: AtomicBool,
    /// What each plugin read of the restricted folders since it started.
    plugin_reads: Mutex<HashMap<String, Vec<Source>>>,
}

/// The plugins that are on in a new workspace. You turn on the others that
/// ship with Noura yourself, in the welcome dialog or in Settings. This is
/// the only list of the defaults.
pub const DEFAULT_PLUGINS: [&str; 2] = ["calendar", "tasks"];

impl WorkspaceEngine {
    pub fn create(root: impl AsRef<Path>) -> Result<Self> {
        let app_data = crate::default_app_data_dir().ok_or_else(|| {
            CoreError::new(
                "app_data_unavailable",
                ErrorCategory::Filesystem,
                "The operating system application-data directory is unavailable",
                "workspace_create",
            )
        })?;
        Self::create_with_app_data(root, app_data)
    }

    pub fn create_with_app_data(
        root: impl AsRef<Path>,
        app_data: impl AsRef<Path>,
    ) -> Result<Self> {
        Self::create_with_identity(root, app_data, None, &DEFAULT_PLUGINS)
    }

    /// Create a workspace in the new folder `root`, with exactly `plugins`
    /// on. The folder must not exist yet, and the one above it must. The
    /// manifest and its plugins go to disk in one write; when that fails,
    /// the new folder goes too.
    pub fn create_new_folder(
        root: impl AsRef<Path>,
        app_data: impl AsRef<Path>,
        plugins: &[String],
    ) -> Result<Self> {
        let root = root.as_ref();
        std::fs::create_dir(root).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                CoreError::new(
                    "folder_exists",
                    ErrorCategory::Conflict,
                    "Something already has this name",
                    "workspace_create",
                )
            } else {
                CoreError::io(error, "workspace_create", root.to_str())
            }
        })?;
        let made = durable::sync_parent(root, "workspace_create")
            .and_then(|()| Self::set_up(root, app_data, plugins));
        if made.is_err() && !root.join(WORKSPACE_MANIFEST_PATH).exists() {
            // Only an empty folder goes: what another app put in it stays.
            let _ = std::fs::remove_dir(root);
        }
        made
    }

    /// Make the plain folder `root` a workspace with exactly `plugins` on,
    /// in one write. When that fails, the folder is as it was.
    pub fn set_up(
        root: impl AsRef<Path>,
        app_data: impl AsRef<Path>,
        plugins: &[String],
    ) -> Result<Self> {
        let root = root.as_ref();
        let settings = root.join(".noura");
        let had_settings = settings.exists();
        let plugins: Vec<&str> = plugins.iter().map(String::as_str).collect();
        let made = Self::create_with_identity(root, app_data, None, &plugins);
        if made.is_err() && !had_settings && !root.join(WORKSPACE_MANIFEST_PATH).exists() {
            let _ = std::fs::remove_dir(&settings);
        }
        made
    }

    /// `plugins` are the ones that are on in the new manifest.
    fn create_with_identity(
        root: impl AsRef<Path>,
        app_data: impl AsRef<Path>,
        workspace_id: Option<&str>,
        plugins: &[&str],
    ) -> Result<Self> {
        let root = root.as_ref();
        std::fs::create_dir_all(root)
            .map_err(|error| CoreError::io(error, "workspace_create", root.to_str()))?;
        let canonical = root
            .canonicalize()
            .map_err(|error| CoreError::io(error, "workspace_create", root.to_str()))?;
        if canonical.join(WORKSPACE_MANIFEST_PATH).exists() {
            return Err(CoreError::new(
                "workspace_exists",
                ErrorCategory::Conflict,
                "A workspace already exists at this location",
                "workspace_create",
            ));
        }
        let now = now_rfc3339();
        let enabled_plugins: Vec<String> = plugins
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .map(|id| (*id).to_owned())
            .collect();
        let manifest = WorkspaceManifest {
            id: workspace_id.map(str::to_owned).unwrap_or_else(|| {
                format!("workspace_{}", ulid::Ulid::new().to_string().to_lowercase())
            }),
            format_version: 1,
            created: now.clone(),
            updated: now,
            enabled_plugins,
            ignore: Vec::new(),
        };
        validate_manifest(&manifest, "workspace_create")?;
        let bytes = serialize_workspace_manifest(&manifest, "workspace_create")?;
        resolve_for_write(&canonical, WORKSPACE_MANIFEST_PATH, "workspace_create")?;
        atomic_write(
            &canonical,
            Path::new(WORKSPACE_MANIFEST_PATH),
            bytes.as_bytes(),
            "workspace_create",
        )?;
        let trash = resolve_for_write(&canonical, ".noura/trash", "workspace_create")?;
        std::fs::create_dir_all(&trash)
            .map_err(|error| CoreError::io(error, "workspace_create", canonical.to_str()))?;
        Self::open_with_app_data(canonical, app_data)
    }

    pub fn open_or_initialize_with_app_data(
        root: impl AsRef<Path>,
        workspace_id: Option<&str>,
        app_data: impl AsRef<Path>,
    ) -> Result<Self> {
        let root = root
            .as_ref()
            .canonicalize()
            .map_err(|error| CoreError::io(error, "workspace_open", root.as_ref().to_str()))?;
        if root
            .join(WORKSPACE_MANIFEST_PATH)
            .try_exists()
            .map_err(|error| {
                CoreError::io(error, "workspace_open", Some(WORKSPACE_MANIFEST_PATH))
            })?
        {
            return Self::open_with_app_data(root, app_data);
        }
        Self::create_with_identity(root, app_data, workspace_id, &DEFAULT_PLUGINS)
    }

    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let app_data = crate::default_app_data_dir().ok_or_else(|| {
            CoreError::new(
                "app_data_unavailable",
                ErrorCategory::Filesystem,
                "The operating system application-data directory is unavailable",
                "workspace_open",
            )
        })?;
        Self::open_with_app_data(root, app_data)
    }

    pub fn open_with_app_data(root: impl AsRef<Path>, app_data: impl AsRef<Path>) -> Result<Self> {
        let root = root
            .as_ref()
            .canonicalize()
            .map_err(|error| CoreError::io(error, "workspace_open", root.as_ref().to_str()))?;
        let manifest_bytes =
            std::fs::read(root.join(WORKSPACE_MANIFEST_PATH)).map_err(|error| {
                CoreError::io(error, "workspace_open", Some(WORKSPACE_MANIFEST_PATH))
            })?;
        let manifest = parse_workspace_manifest(&manifest_bytes, "workspace_open")?;
        let local_dir = app_data.as_ref().join("workspaces").join(&manifest.id);
        std::fs::create_dir_all(&local_dir)
            .map_err(|error| CoreError::io(error, "workspace_open", local_dir.to_str()))?;
        let index_path = local_dir.join("index.sqlite");
        let (index, rebuild) = open_index(&index_path)?;
        let (event_sender, _) = tokio::sync::broadcast::channel(256);
        let self_writes = Arc::new(Mutex::new(OwnWrites::default()));
        let dirty = Arc::new(AtomicBool::new(false));
        let watched = Arc::new(AtomicBool::new(false));
        let stale = dirty.clone();
        let watcher = WatchCoordinator::start(
            &root,
            dirty_marker(root.clone(), self_writes.clone(), watched.clone()),
            move || stale.store(true, Ordering::SeqCst),
        );
        let engine = Self {
            root,
            manifest: std::sync::RwLock::new(manifest),
            index_path,
            index: Arc::new(Mutex::new(index)),
            lock_path: local_dir.join("workspace.lock"),
            event_sender,
            watcher,
            self_writes,
            dirty,
            synced_moves: Mutex::default(),
            watched,
            malformed_objects: Mutex::new(HashMap::new()),
            catching_up: AtomicU64::new(0),
            kept_listing: Mutex::default(),
            unannounced_changes: AtomicU64::new(0),
            work: Work::default(),
            scan_state: Mutex::new(ScanState::default()),
            ignores: Mutex::new(None),
            link_targets: Mutex::new(None),
            file_targets: Mutex::new(None),
            change_gate: parking_lot::ReentrantMutex::new(()),
            stuck_chat_mutations: Mutex::new(Vec::new()),
            failed_chat_recoveries: Mutex::new(HashMap::new()),
            #[cfg(any(test, feature = "test-hooks"))]
            chat_recovery_probe: ChatRecoveryProbe::default(),
            #[cfg(any(test, feature = "test-hooks"))]
            watch_polls: reconcile::WatchPolls::default(),
            own_changes: AtomicU64::new(0),
            outside_changes: AtomicU64::new(0),
            chat_mutation_fault: Mutex::new(None),
            system_trash: std::sync::RwLock::new(None),
            moved_links: Mutex::new(Vec::new()),
            typed_links: typed_links::TypedLinks::open(&local_dir),
            stale_links: Mutex::new(Default::default()),
            #[cfg(any(test, feature = "test-hooks"))]
            link_rewrite_hook: Mutex::new(None),
            #[cfg(any(test, feature = "test-hooks"))]
            rewrite_wait_hook: Mutex::new(None),
            run_scopes: Mutex::new(HashMap::new()),
            stale_records: Mutex::new(HashSet::new()),
            #[cfg(any(test, feature = "test-hooks"))]
            undo_fault: Mutex::new(None),
            #[cfg(any(test, feature = "test-hooks"))]
            write_back_fault: Mutex::new(None),
            #[cfg(any(test, feature = "test-hooks"))]
            run_changes_logged: AtomicU64::new(0),
            #[cfg(any(test, feature = "test-hooks"))]
            windows_sync_names: AtomicBool::new(cfg!(windows)),
            file_ids: file_ids::FileIds::default(),
            authorship: Mutex::new(authorship::AuthorshipState::default()),
            here: Mutex::new(()),
            found_domains: std::sync::OnceLock::new(),
            own_revisions: Mutex::new(HashMap::new()),
            notes_own: AtomicBool::new(false),
            plugin_reads: Mutex::new(HashMap::new()),
        };
        engine.recover_pending_chat_mutations()?;
        if rebuild {
            engine.rebuild_index()?;
        }
        engine.reconcile()?;
        engine.emit(
            "workspace:ready",
            EventSource::Reconciliation,
            serde_json::json!({}),
        );
        Ok(engine)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether this engine maps canonical sync paths to Windows-safe local
    /// aliases.
    fn windows_sync_names(&self) -> bool {
        #[cfg(any(test, feature = "test-hooks"))]
        {
            self.windows_sync_names.load(Ordering::Relaxed)
        }
        #[cfg(not(any(test, feature = "test-hooks")))]
        {
            cfg!(windows)
        }
    }

    /// Test hook: make the sync path mapping act as on Windows, or as on
    /// POSIX, so tests can exercise the Windows aliases on any platform.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn set_windows_sync_names(&self, windows: bool) {
        self.windows_sync_names.store(windows, Ordering::Relaxed);
    }

    /// The local relative path for a canonical sync path. On POSIX this is
    /// `canonical` itself; on Windows it is the reversible alias.
    pub fn sync_local_path(&self, canonical: &str) -> String {
        if self.windows_sync_names() {
            crate::sync_names::encode_path(canonical)
        } else {
            canonical.to_owned()
        }
    }

    /// The local relative path for a canonical sync path checked against
    /// the canonical path rules first, so the Windows alias never turns a
    /// special component into an ordinary local name.
    fn sync_local_path_checked(&self, canonical: &str, operation: &str) -> Result<String> {
        if canonical.is_empty() {
            return Err(CoreError::validation(
                "empty_path",
                "A relative path is required",
                operation,
            ));
        }
        if canonical.contains('\0')
            || canonical
                .split('/')
                .any(|part| part.is_empty() || part == "." || part == "..")
        {
            return Err(CoreError::validation(
                "unsafe_path",
                "Path traversal and special path components are not accepted",
                operation,
            ));
        }
        Ok(self.sync_local_path(canonical))
    }

    /// The canonical sync path for a local relative path. On POSIX this is
    /// `local` itself; on Windows it is `None` when the local name isn't a
    /// valid alias.
    pub fn sync_canonical_path(&self, local: &str) -> Option<String> {
        if self.windows_sync_names() {
            crate::sync_names::decode_path(local)
        } else {
            Some(local.to_owned())
        }
    }

    /// The absolute local path in the workspace for a canonical sync path.
    pub fn sync_local_join(&self, canonical: &str) -> PathBuf {
        self.root.join(self.sync_local_path(canonical))
    }

    /// Sets who this device's sync account and the workspace's members
    /// are, and who reads each restricted domain: device state the sync
    /// journal supplies.
    pub fn set_sync_people(
        &self,
        synced: bool,
        own: Option<String>,
        members: Vec<Person>,
        domains: Vec<(String, Vec<Person>)>,
    ) {
        let mut state = self.authorship.lock().unwrap_or_else(|e| e.into_inner());
        state.synced = synced;
        state.own = own;
        state.members = members;
        state.domains = domains.into_iter().collect();
    }

    /// Replaces the file authorship map from the sync journal. Journal paths
    /// are canonical; local lookups use the local alias on Windows.
    pub fn set_file_authors(&self, files: Vec<(String, String, Option<String>)>) {
        let files: Vec<(String, String, Option<String>)> = files
            .into_iter()
            .map(|(path, revision, account)| (self.sync_local_path(&path), revision, account))
            .collect();
        let mut state = self.authorship.lock().unwrap_or_else(|e| e.into_inner());
        state.files = files
            .into_iter()
            .map(|(path, revision, account)| (path, (revision, account)))
            .collect();
    }

    /// Sets which objects belong to a restricted folder, by stable ID, from
    /// the sync journal. Journal folders are canonical, as its paths are.
    pub fn set_restricted_objects(&self, objects: Vec<(String, RestrictedObject)>) {
        let objects = objects
            .into_iter()
            .map(|(id, mut object)| {
                object.folder = object.folder.map(|folder| self.sync_local_path(&folder));
                (id, object)
            })
            .collect();
        let mut state = self.authorship.lock().unwrap_or_else(|e| e.into_inner());
        state.restricted = objects;
    }

    /// Whether the journal has any object in a restricted folder.
    pub fn has_restricted_objects(&self) -> bool {
        let state = self.authorship.lock().unwrap_or_else(|e| e.into_inner());
        !state.restricted.is_empty()
    }

    /// The restricted folder the object `id` belongs to. A file that left
    /// the folder belongs to it until its move is confirmed.
    pub fn restricted_object(&self, id: &str) -> Option<RestrictedObject> {
        let state = self.authorship.lock().unwrap_or_else(|e| e.into_inner());
        state.restricted.get(id).cloned()
    }

    /// Records that `path` holds `revision`, written by `account`, or by an
    /// unknown signer when none.
    pub fn note_file_author(&self, path: &str, revision: &str, account: Option<&str>) {
        let mut state = self.authorship.lock().unwrap_or_else(|e| e.into_inner());
        state.files.insert(
            path.to_owned(),
            (revision.to_owned(), account.map(str::to_owned)),
        );
    }

    /// What the journal knows of `path`'s author at `revision`.
    pub fn author_of(&self, path: &str, revision: &str) -> AuthorRecord {
        let state = self.authorship.lock().unwrap_or_else(|e| e.into_inner());
        match state.files.get(path) {
            Some((known, account)) if known == revision => AuthorRecord::Known {
                account: account.clone(),
            },
            Some(_) => AuthorRecord::Changed,
            None => AuthorRecord::NoEntry,
        }
    }

    /// Whether this folder syncs.
    pub fn workspace_syncs(&self) -> bool {
        self.authorship
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .synced
    }

    /// Whether this folder syncs and has another member than this device's
    /// account.
    pub fn shared_workspace(&self) -> bool {
        let state = self.authorship.lock().unwrap_or_else(|e| e.into_inner());
        state.synced && state.shared()
    }

    /// The label of `account` in this workspace's membership.
    pub fn member_label(&self, account: &str) -> String {
        let state = self.authorship.lock().unwrap_or_else(|e| e.into_inner());
        state.label(account)
    }

    /// The readers of `domain`, a restricted domain's hex ID or `None` for
    /// the workspace domain.
    pub fn domain_readers(&self, domain: Option<&str>) -> Vec<Person> {
        let state = self.authorship.lock().unwrap_or_else(|e| e.into_inner());
        match domain {
            Some(domain) => state.domains.get(domain).cloned().unwrap_or_default(),
            None => state.members.clone(),
        }
    }

    /// Whether the workspace syncs and holds folders that fewer people read
    /// than the rest of it.
    pub fn has_private_folders(&self) -> bool {
        let state = self.authorship.lock().unwrap_or_else(|e| e.into_inner());
        state.synced
            && state.domains.values().any(|readers| {
                state.members.iter().any(|member| {
                    !readers
                        .iter()
                        .any(|reader| reader.account == member.account)
                })
            })
    }

    /// Resolve a workspace-managed relative path for a native desktop action.
    ///
    /// Uses the same traversal/symlink validation as mutations; only the
    /// operation label differs. Returns the canonical absolute destination.
    pub fn resolve_managed_path(&self, relative: &str, operation: &str) -> Result<PathBuf> {
        resolve_for_write(&self.root, relative, operation)
    }
    pub fn index_path(&self) -> &Path {
        &self.index_path
    }
    pub fn subscribe(&self) -> tokio::sync::broadcast::Receiver<CoreEvent> {
        self.event_sender.subscribe()
    }
    pub fn state(&self) -> WorkspaceState {
        let (indexed_files, mut diagnostics) =
            self.index.lock().ok().map_or((0, Vec::new()), |index| {
                (
                    index.file_count().unwrap_or(0),
                    index.diagnostics().unwrap_or_default(),
                )
            });
        if let Ok(scan) = self.scan_state.lock() {
            diagnostics.extend(scan.diagnostics.iter().cloned());
        }
        diagnostics.extend(self.stale_link_diagnostics());
        WorkspaceState {
            phase: WorkspacePhase::Ready,
            workspace_id: Some(self.current_workspace_id()),
            root_path: self.root.to_str().map(str::to_owned),
            indexed_files,
            diagnostics,
        }
    }

    /// Every stable ID that more than one file uses, with those files.
    pub fn identity_conflicts(&self) -> Result<Vec<crate::IdentityConflict>> {
        self.index
            .lock()
            .map_err(|_| lock_error("diagnostics"))?
            .identity_conflicts()
    }

    /// How many file changes this engine has announced, by who made them.
    pub fn change_counts(&self) -> ChangeCounts {
        ChangeCounts {
            own: self.own_changes.load(Ordering::SeqCst),
            outside: self.outside_changes.load(Ordering::SeqCst),
        }
    }

    /// Run `read` while no write, walk or watcher batch can change the
    /// files or the index, and return its result with the change counts as
    /// they stand when it ends. A listing made inside `read` shows exactly
    /// the changes those counts count, so comparing two readings tells
    /// which listing is newer.
    pub fn read_settled<T>(&self, read: impl FnOnce() -> T) -> (T, ChangeCounts) {
        let _changes = self.hold_changes();
        let value = read();
        (value, self.change_counts())
    }

    /// Hold off walks and other writes until the guard drops. A write that
    /// reconciles after it releases [`Self::write_lock`] holds this across
    /// both, so no walk runs in between.
    fn hold_changes(&self) -> parking_lot::ReentrantMutexGuard<'_, ()> {
        self.change_gate.lock()
    }

    fn write_lock(&self, operation: &str) -> Result<WorkspaceLock<'_>> {
        // Always before the file lock, so the two are taken in one order.
        let gate = self.hold_changes();
        if let Some(parent) = self.lock_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| CoreError::io(error, operation, parent.to_str()))?;
        }
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&self.lock_path)
            .map_err(|error| CoreError::io(error, operation, self.lock_path.to_str()))?;
        file.lock_exclusive()
            .map_err(|error| CoreError::io(error, operation, self.lock_path.to_str()))?;
        WRITE_LOCKS_HELD.with(|held| held.set(held.get() + 1));
        Ok(WorkspaceLock { file, _gate: gate })
    }

    /// How much this engine read since it opened.
    pub fn work_counts(&self) -> WorkCounts {
        WorkCounts {
            walks: self.work.walks.load(Ordering::Relaxed),
            listings: self.work.listings.load(Ordering::Relaxed),
            objects_listed: self.work.objects_listed.load(Ordering::Relaxed),
            checks: self.work.checks.load(Ordering::Relaxed),
            restricted_looks: self.work.restricted_looks.load(Ordering::Relaxed),
        }
    }

    fn emit(&self, event_type: &str, source: EventSource, payload: serde_json::Value) {
        if announces_file_change(event_type) {
            self.note_listing_change(source, &payload);
            let count = match source {
                EventSource::Application => &self.own_changes,
                EventSource::External | EventSource::Reconciliation | EventSource::Sync => {
                    &self.outside_changes
                }
            };
            count.fetch_add(1, Ordering::SeqCst);
        }
        let _ = self.event_sender.send(CoreEvent {
            event_id: uuid::Uuid::new_v4().to_string(),
            event_type: event_type.into(),
            workspace_id: self.current_workspace_id(),
            occurred_at: now_rfc3339(),
            source,
            payload,
        });
    }

    /// Note that this engine is about to write `revision` to `relative`, or
    /// delete it when `revision` is `None`, along with the folders the
    /// write creates or changes. Call it before touching the disk: the
    /// watcher can report the change before the write returns, and an
    /// unexpected change reads as another app's.
    fn expect_own_write(&self, relative: &str, revision: Option<&str>) {
        if self.notes_own.load(Ordering::SeqCst)
            && let Some(revision) = revision
            && let Ok(mut own) = self.own_revisions.lock()
        {
            own.insert(relative.to_owned(), revision.to_owned());
        }
        let expected = match revision {
            Some(revision) => own_writes::Expected::Revision(revision.to_owned()),
            None => own_writes::Expected::Deleted,
        };
        if let Ok(mut journal) = self.self_writes.lock() {
            journal.expect(&self.root, relative, expected, std::time::Instant::now());
        }
    }

    /// Forget an expected write that failed.
    fn forget_own_write(&self, relative: &str) {
        if let Ok(mut journal) = self.self_writes.lock() {
            journal.forget(&self.root, relative);
        }
    }

    /// Note that this engine is about to create the folder `relative`,
    /// along with the folders above it that don't exist yet.
    fn expect_own_folder(&self, relative: &str) {
        if let Ok(mut journal) = self.self_writes.lock() {
            journal.expect(
                &self.root,
                relative,
                own_writes::Expected::Folder,
                std::time::Instant::now(),
            );
        }
    }

    /// Note the file at `relative` as this engine just left it, for a write
    /// whose content isn't known before it lands. Reserve the path with
    /// [`Self::expect_own_write`] before touching the disk so `dirty_marker`
    /// covers it on the watcher thread without holding the change gate, then
    /// call this while the change gate is still held so the committed stat is
    /// in place before `poll_external_changes` inspects the report.
    fn expect_own_file(&self, relative: &str) {
        let Ok(metadata) = std::fs::symlink_metadata(self.root.join(relative)) else {
            return;
        };
        let expected = own_writes::Expected::Unchanged(own_writes::Stat::of(&metadata));
        if let Ok(mut journal) = self.self_writes.lock() {
            journal.expect(&self.root, relative, expected, std::time::Instant::now());
        }
    }

    /// Note that this engine is about to move the file or folder at `from`
    /// to `to`, or out of the workspace when `to` is `None`. `from` and
    /// everything in it then read as gone and `to` and everything in it as
    /// the item, unchanged, along with the folders the move creates or
    /// changes. After a case-only rename both names show the item. Call it
    /// before touching the disk. Returns every path it noted, for
    /// [`Self::forget_own_writes`].
    fn expect_own_move(&self, from: &str, to: Option<&str>) -> Vec<String> {
        use own_writes::Expected;

        let source = self.root.join(from);
        let case_only = to.is_some_and(|to| same_file(&source, &self.root.join(to)));
        let items = own_writes::moved_items(&source);
        let now = std::time::Instant::now();
        let mut noted = Vec::new();
        let Ok(mut journal) = self.self_writes.lock() else {
            return noted;
        };
        for (inner, moved) in items {
            let inside = |item: &str| match inner.as_str() {
                "" => item.to_owned(),
                inner => format!("{item}/{inner}"),
            };
            let left = if case_only {
                moved.clone()
            } else {
                Expected::Deleted
            };
            let mut paths = vec![(inside(from), left)];
            if let Some(to) = to {
                paths.push((inside(to), moved));
            }
            for (path, expected) in paths {
                // The item's own entries also note the folders above it.
                if inner.is_empty() {
                    journal.expect(&self.root, &path, expected, now);
                } else {
                    journal.expect_only(&path, expected, now);
                }
                noted.push(path);
            }
        }
        noted
    }

    /// Forget expected changes that never happened.
    fn forget_own_writes(&self, relative_paths: &[String]) {
        if let Ok(mut journal) = self.self_writes.lock() {
            for relative in relative_paths {
                journal.forget(&self.root, relative);
            }
        }
    }

    /// Announce a change this engine made to the files or folders at
    /// `relative_paths`. A view then lists the workspace again, even when
    /// no index entry changed, as for a new folder or a moved picture.
    fn announce_own_change(&self, relative_paths: &[&str]) {
        self.emit(
            "file:changed",
            EventSource::Application,
            serde_json::json!({ "paths": relative_paths }),
        );
    }

    /// How the index took a change whose file is committed. The files are
    /// canonical, so an index that couldn't record the change doesn't fail
    /// it. The index is stale then, and the next read walks the workspace
    /// again, so it finds the files the index missed once the index takes
    /// writes. The watcher's report of the file can't be the one to mark
    /// it: the report reads as this engine's own write and marks nothing.
    fn index_outcome(&self, result: Result<()>) -> (IndexStatus, Vec<CoreWarning>) {
        match result {
            Ok(()) => (IndexStatus::Updated, Vec::new()),
            Err(_) => {
                self.dirty.store(true, Ordering::SeqCst);
                self.emit(
                    "workspace:index-stale",
                    EventSource::Application,
                    serde_json::json!({ "repairScheduled": true }),
                );
                (
                    IndexStatus::RepairPending,
                    vec![CoreWarning {
                        code: "index_repair_pending".into(),
                        message: "The file was committed, but the local index needs reconciliation"
                            .into(),
                    }],
                )
            }
        }
    }
}

/// Open a workspace's index, and say whether it must be rebuilt from the
/// files: it's missing, it isn't a database anymore, or a rebuild stopped
/// before it finished. An unfinished rebuild never destroyed the previous
/// index, so that index stays in use until the rebuild completes.
fn open_index(path: &Path) -> Result<(IndexStore, bool)> {
    let next = path.with_extension("sqlite.next");
    let previous = path.with_extension("sqlite.previous");
    let exists = |path: &Path| {
        path.try_exists()
            .map_err(|error| CoreError::io(error, "index_open", path.to_str()))
    };
    let unfinished = exists(&next)? || exists(&previous)?;
    if !exists(path)? && exists(&previous)? {
        // The rebuild set the index aside and stopped before the new one
        // took its place.
        std::fs::rename(&previous, path)
            .map_err(|error| CoreError::io(error, "index_open", path.to_str()))?;
    }
    if !exists(path)? {
        return Ok((IndexStore::in_memory()?, true));
    }
    match IndexStore::open(path) {
        Ok(index) => Ok((index, unfinished)),
        Err(error) if error.code == "index_damaged" => {
            tracing::warn!(details = ?error.details, "the index is damaged; rebuilding it");
            remove_index_files(path, "index_open")?;
            Ok((IndexStore::in_memory()?, true))
        }
        Err(error) => Err(error),
    }
}

/// Delete an index database and the journal files SQLite keeps beside it.
pub(super) fn remove_index_files(path: &Path, operation: &str) -> Result<()> {
    let name = path.as_os_str();
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let mut file = name.to_owned();
        file.push(suffix);
        let file = PathBuf::from(file);
        match std::fs::remove_file(&file) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(CoreError::io(error, operation, file.to_str())),
        }
    }
    Ok(())
}

/// What one poll of the native watcher found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WatchPoll {
    /// The workspace paths another app changed.
    pub changed: Vec<String>,
    /// Whether the watcher lost events, so a full rescan ran instead. The
    /// rescan can find changes no index entry holds, such as a new folder,
    /// so a caller that shows the files lists them again.
    pub rescanned: bool,
}

#[derive(Default)]
struct Work {
    walks: AtomicU64,
    listings: AtomicU64,
    objects_listed: AtomicU64,
    checks: AtomicU64,
    restricted_looks: AtomicU64,
}

/// How much an engine read since it opened. Every count only grows, so two
/// readings tell what an action cost.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorkCounts {
    /// Walks of the whole workspace that updated the index.
    pub walks: u64,
    /// Listings that asked the disk for the whole workspace. One that
    /// found the index stale counts as a walk too.
    pub listings: u64,
    /// Files read to list the objects of a type.
    pub objects_listed: u64,
    /// Checks for changes the watcher didn't report, which look at every
    /// file's size and time and read only what differs.
    pub checks: u64,
    /// Looks through every folder for the restricted ones.
    pub restricted_looks: u64,
}

impl WorkCounts {
    /// What was read between the reading `earlier` and this one.
    pub fn since(self, earlier: Self) -> Self {
        Self {
            walks: self.walks.saturating_sub(earlier.walks),
            listings: self.listings.saturating_sub(earlier.listings),
            objects_listed: self.objects_listed.saturating_sub(earlier.objects_listed),
            checks: self.checks.saturating_sub(earlier.checks),
            restricted_looks: self
                .restricted_looks
                .saturating_sub(earlier.restricted_looks),
        }
    }
}

/// File changes an engine has announced, by who made them. Both counts
/// only grow, so a caller compares two readings to learn what happened in
/// between.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChangeCounts {
    /// Changes this engine made.
    pub own: u64,
    /// Changes another app, a cloud drive or a sync made, which the
    /// watcher or a walk found.
    pub outside: u64,
}

impl ChangeCounts {
    /// Whether these counts miss a change that `later` counts, so they were
    /// read before it.
    pub fn is_before(self, later: Self) -> bool {
        self.own < later.own || self.outside < later.outside
    }
}

/// Whether an event says files or their index entries changed.
fn announces_file_change(event_type: &str) -> bool {
    event_type.starts_with("file:")
        || event_type.starts_with("object:")
        || event_type.starts_with("objects:")
        || matches!(
            event_type,
            "search:index-updated" | "workspace:manifest-updated"
        )
}

/// The cross-process write lock, which also holds the change gate.
struct WorkspaceLock<'a> {
    file: File,
    _gate: parking_lot::ReentrantMutexGuard<'a, ()>,
}
impl Drop for WorkspaceLock<'_> {
    fn drop(&mut self) {
        let _ = self.file.unlock();
        WRITE_LOCKS_HELD.with(|held| held.set(held.get().saturating_sub(1)));
    }
}

thread_local! {
    /// How many [`WorkspaceLock`]s this thread holds. The file lock isn't
    /// reentrant, so work that takes it, such as following moved links,
    /// waits while the thread holds one.
    static WRITE_LOCKS_HELD: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Whether this thread holds the workspace's write lock.
fn holds_write_lock() -> bool {
    WRITE_LOCKS_HELD.with(|held| held.get() > 0)
}

fn lock_error(operation: &str) -> CoreError {
    CoreError::new(
        "lock_poisoned",
        ErrorCategory::Transient,
        "A local workspace lock is unavailable",
        operation,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn a_settled_read_shows_exactly_the_changes_its_counts_count() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        let start = engine.change_counts();
        let folders = 120;
        std::thread::scope(|scope| {
            let writer = scope.spawn(|| {
                for folder in 0..folders {
                    engine.create_folder(&format!("F{folder:03}")).unwrap();
                }
            });
            let mut reads = 0;
            while !writer.is_finished() || reads == 0 {
                let (entries, counts) =
                    engine.read_settled(|| engine.list_workspace_entries().unwrap());
                // Each new folder is one announced change.
                assert_eq!(entries.len() as u64, counts.own - start.own);
                reads += 1;
            }
            writer.join().unwrap();
        });
        let (entries, counts) = engine.read_settled(|| engine.list_workspace_entries().unwrap());
        assert_eq!(entries.len(), folders);
        assert_eq!(counts.own - start.own, folders as u64);
        assert!(!counts.is_before(start) && start.is_before(counts));
    }

    #[test]
    fn create_does_not_overwrite_an_existing_manifest() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        std::fs::create_dir(workspace.path().join(".noura")).unwrap();
        std::fs::write(workspace.path().join(WORKSPACE_MANIFEST_PATH), "sentinel").unwrap();
        let error = WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path())
            .err()
            .unwrap();
        assert_eq!(error.code, "workspace_exists");
        assert_eq!(
            std::fs::read_to_string(workspace.path().join(WORKSPACE_MANIFEST_PATH)).unwrap(),
            "sentinel"
        );
    }

    #[test]
    fn create_treats_root_workspace_yaml_as_an_ordinary_file() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        std::fs::write(workspace.path().join("workspace.yaml"), "user content").unwrap();

        WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();

        assert_eq!(
            (
                std::fs::read_to_string(workspace.path().join("workspace.yaml")).unwrap(),
                workspace.path().join(WORKSPACE_MANIFEST_PATH).is_file(),
            ),
            ("user content".to_owned(), true)
        );
    }

    #[test]
    fn open_or_initialize_adds_metadata_to_an_existing_folder() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        std::fs::write(workspace.path().join("existing.md"), "# Existing\n").unwrap();

        WorkspaceEngine::open_or_initialize_with_app_data(workspace.path(), None, app_data.path())
            .unwrap();

        assert_eq!(
            std::fs::read_to_string(workspace.path().join("existing.md")).unwrap(),
            "# Existing\n"
        );
        assert!(workspace.path().join(".noura/trash").is_dir());
        assert!(workspace.path().join(WORKSPACE_MANIFEST_PATH).is_file());
    }

    #[test]
    fn open_or_initialize_does_not_create_a_missing_folder() {
        let parent = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let workspace = parent.path().join("missing");

        let error =
            WorkspaceEngine::open_or_initialize_with_app_data(&workspace, None, app_data.path())
                .err()
                .unwrap();

        assert_eq!(error.operation, "workspace_open");
        assert!(!workspace.exists());
    }

    #[test]
    fn open_or_initialize_reuses_a_saved_workspace_identity() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let workspace_id = "workspace_01j00000000000000000000000";

        let engine = WorkspaceEngine::open_or_initialize_with_app_data(
            workspace.path(),
            Some(workspace_id),
            app_data.path(),
        )
        .unwrap();

        assert_eq!(engine.manifest().id, workspace_id);
    }

    #[test]
    fn open_or_initialize_rejects_an_invalid_saved_identity_before_writing() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();

        let error = WorkspaceEngine::open_or_initialize_with_app_data(
            workspace.path(),
            Some("../../outside"),
            app_data.path(),
        )
        .err()
        .unwrap();

        assert_eq!(error.code, "invalid_workspace_id");
        assert!(!workspace.path().join(WORKSPACE_MANIFEST_PATH).exists());
    }

    #[test]
    fn invalid_workspace_id_is_rejected_before_creating_local_state() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        std::fs::create_dir(workspace.path().join(".noura")).unwrap();
        std::fs::write(workspace.path().join(WORKSPACE_MANIFEST_PATH), "id: ../../outside\nformat_version: 1\ncreated: 2026-08-27T12:00:00Z\nupdated: 2026-08-27T12:00:00Z\nenabled_plugins: []\nignore: []\n").unwrap();
        let error = WorkspaceEngine::open_with_app_data(workspace.path(), app_data.path())
            .err()
            .unwrap();
        assert_eq!(error.code, "invalid_workspace_id");
        assert!(!app_data.path().join("outside").exists());
    }

    #[cfg(unix)]
    #[test]
    fn create_rejects_a_symlinked_internal_directory() {
        let workspace = tempdir().unwrap();
        let outside = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), workspace.path().join(".noura")).unwrap();
        let error = WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path())
            .err()
            .unwrap();
        assert_eq!(error.code, "symlink_escape");
        assert!(!outside.path().join("trash").exists());
    }
}

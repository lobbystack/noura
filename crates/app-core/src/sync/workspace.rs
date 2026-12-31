//! The desktop sync client of one folder (docs/workspace-format/sync-v2.md
//! §13 to §16, §25): it keeps a workspace's files in step with your other
//! desktops over sync v2.
//!
//! Turning sync on creates the remote workspace in one request and uploads
//! the folder. Every change to the workspace's files, from Noura or from
//! another program, becomes a padded, encrypted operation signed into this
//! device's chain, persisted in the journal's outbox before anything is
//! sent, and pushed one push at a time. One pull per round fetches the
//! domain, checks each record before it decrypts it, applies the changes
//! through `local-core`'s checked writes and only then advances the
//! cursor. Conflicts keep both versions.
//!
//! [`WorkspaceSync`] holds the folder's state and needs no network to
//! capture changes; the calls that reach the server take the device's
//! [`SyncService`].

mod access;
mod approve;
mod arriving;
mod bootstrap;
mod capture;
mod cleared;
mod copies;
mod domains;
mod file_ids;
mod finding;
pub mod gains;
mod here;
mod moves;
mod people;
pub mod presence;
mod progress;
pub mod rebuild;
pub mod restore;
mod saved;
mod sending;
mod settings_copies;
mod settle;
pub mod state;
pub mod text;
mod text_log;
mod traces;
mod unread;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use local_core::WorkspaceEngine;
use sync_key_envelope::v2::unwrap;
use sync_protocol::chain::{ChainError, ChainFetcher, ChainRecord, ChainVerdict, Fetched};
use sync_protocol::codec::{Bytes, Decode, Encode, Sorted, Text};
use sync_protocol::crypto::{hash, random_nonce};
use sync_protocol::keys::{
    SkippedEpochRecord, judge_skipped_epoch_record, key_matches, open_lineage, walk_lineage,
};
use sync_protocol::live::LiveOp;
use sync_protocol::matching::{domain_of, synced_path};
use sync_protocol::messages::{
    ChainConflictDetail, Entry, EntryRecord, FileTooLargeDetail, Frame, FrameAction, MAX_BODY,
    Page, PageStatus, PullCursor, PushFailureDetail, Receipt, RecordRef, records_frame_action,
    records_frame_is_well_formed,
};
use sync_protocol::policy::PolicyChain;
use sync_protocol::records::{
    Content, Cover, DeleteReason, OpClass, Operation, Payload, PayloadKind, PolicyKind, Profile,
    ProfilePayload, Role, Signed, SyncPath,
};
use sync_protocol::types::{Digest, Id, Nonce, SecretKey};

use capture::{Change, Found};
pub use capture::{SkipWhy, Skipped};
use cleared::{Cleared, Sealable};
use finding::Finding;
pub use moves::{HeldFile, MOVE_WAIT, MoveReview};
pub use progress::ProgressSink;
use settle::{Bodies, Body};
pub use state::Ended;
use state::{
    BlobMeta, Content as Carried, Held, KeptBlob, Log, Object, OpKey, Outgoing, Own, ProfileMark,
    State, StateInfo, Wanted,
};
use unread::Gone;

use super::journal::{self, Journal};
use super::marks::{Mark, blob_wrap_key};
use super::registry::Registry;
use super::{DeviceCredentials, Pushed, RemoteWorkspace, Secrets, SyncError, SyncService, random};

/// Closes a workspace on the server, counting `not_found` as already closed.
async fn close_workspace_copy(service: &mut SyncService, workspace: Id) -> Result<(), SyncError> {
    match service.client().close_workspace(workspace).await {
        Ok(()) => Ok(()),
        Err(SyncError::Refused { code, .. }) if code == "not_found" => Ok(()),
        Err(error) => Err(error),
    }
}

/// The longest a pull waits for new records (§15).
pub const PULL_WAIT_SECONDS: u32 = 25;
/// The re-seals per chain position that no newer epoch or policy change
/// forces (§14, §27).
pub const RESEAL_LIMIT: u32 = 3;
/// The longest random wait before a device writes again other devices'
/// records under an epoch a replacement skipped (§9).
pub const REWRITE_WAIT: std::time::Duration = std::time::Duration::from_secs(60);

/// The longest random wait before a writer signs a checkpoint that fell
/// due (§17).
pub const CHECKPOINT_WAIT: std::time::Duration = std::time::Duration::from_secs(60);
/// How far below 1 MiB a push stays, for its framing.
const PUSH_MARGIN: usize = 4_096;

/// What one round did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Round {
    /// The local changes it signed into the outbox.
    pub captured: usize,
    /// The records the server acknowledged.
    pub pushed: usize,
    /// The other devices' records it applied.
    pub applied: usize,
    /// Whether the pull waits for a key before it goes on (§13).
    pub waiting_for_key: bool,
}

/// One branch of a conflict, as the review lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    /// The device that wrote it.
    pub device: Id,
    /// Its path, or `None` for a delete.
    pub path: Option<String>,
    /// Whether the local file holds it.
    pub on_disk: bool,
    /// Its position, which choosing names.
    pub key: OpKey,
}

/// An object whose live set holds two or more different states (§16).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// The object.
    pub rid: Id,
    /// Its branches, lowest operation digest first.
    pub branches: Vec<Branch>,
}

/// What sync shows of a folder (§30, Settings).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// The workspace's name.
    pub name: String,
    /// Records signed and not yet acknowledged.
    pub pending: usize,
    /// Objects in conflict.
    pub conflicts: usize,
    /// Changes the server refused for lack of space, which stay on this
    /// device until space frees up (§20).
    pub waiting_for_space: usize,
    /// Files sync leaves out.
    pub skipped: Vec<Skipped>,
    /// Unix seconds of the last round without an error.
    pub last_success: Option<u64>,
    /// Records that didn't open, attributed to their signers.
    pub unreadable: usize,
    /// Local versions held for review.
    pub held: usize,
    /// Folders whose files wait until you confirm where they go.
    pub held_roots: usize,
    /// Versions an earlier journal's review store kept.
    pub archived: usize,
    /// The change that took this device's access, after which it syncs
    /// nothing more and the files stay as they are (§15).
    pub ended: Option<Ended>,
    /// Objects the device refuses to write.
    pub refused: usize,
    /// Files deleted on another device while this one was away, which wait
    /// for you (§18).
    pub deleted_away: usize,
    /// The workspace's usage against its quota, once the server reported
    /// it (§20).
    pub usage: Option<Usage>,
    /// Whether the workspace is over its owner's plan, so this device's
    /// changes wait (§20).
    pub over_plan: bool,
    /// The largest file the owner's plan allows, once the server named it.
    pub max_file: Option<u64>,
    /// What a restore lost that stopped this workspace (§14).
    pub restore_lost: Option<restore::Lost>,
    /// A rollback that holds this workspace until the generation changes.
    pub rollback: Option<String>,
    /// The generation of a restore the app hasn't shown you yet.
    pub restored: Option<u64>,
    /// What a restore left for you to review.
    pub to_review: Vec<String>,
    /// Whether a gap in a device's chain holds this workspace.
    pub chain_gap: bool,
    /// Whether this device's account owns the workspace, as far as it knows.
    pub owner: bool,
    /// The paths this device wrote again after a restore.
    pub written_again: Vec<String>,
    /// Whether sync hasn't caught up yet or is actively transferring
    /// changes.
    pub syncing: bool,
    /// Real-time progress while sync is actively working.
    pub progress: Option<crate::folder_sync::SyncProgress>,
}

/// A workspace's storage, as `GET /v2/workspaces` reports it (§20).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    /// The bytes that count toward the quota.
    pub used: u64,
    /// The bytes of history, which yield to the quota.
    pub history: u64,
    /// The quota, absent when unlimited.
    pub quota: Option<u64>,
}

/// How long the device keeps the usage it last read.
const USAGE_REFRESH: std::time::Duration = std::time::Duration::from_secs(60);
/// How long the device keeps the largest file of another owner's plan.
const MAX_FILE_REFRESH: std::time::Duration = std::time::Duration::from_secs(60 * 60);
/// How often a sync that a change ended looks for its access again.
const ACCESS_RECHECK: std::time::Duration = std::time::Duration::from_secs(60);
/// How often one push fetches again before it leaves the rest to the next.
const MAX_LOOKS: usize = 64;
/// Maximum number of blobs uploaded concurrently in one wave.
const CONCURRENT_BLOBS: usize = 4;
/// How often `upload_blobs` checkpoints completed uploads to the journal.
const UPLOAD_SAVE_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// The sync state of one folder.
pub struct WorkspaceSync {
    engine: Arc<WorkspaceEngine>,
    journal: Journal,
    /// What the journal's part files hold.
    saved: saved::Saved,
    state: State,
    mark: Mark,
    credentials: DeviceCredentials,
    secrets: Secrets,
    /// The epoch keys the device holds, by epoch.
    keys: BTreeMap<u64, SecretKey>,
    /// The verified policy and keys, once the device reached the server.
    remote: Option<RemoteWorkspace>,
    skipped: Vec<Skipped>,
    /// Whether a test signs a path without checking it.
    #[cfg(feature = "test-hooks")]
    any_path: bool,
    /// Whether a test reads records as Noura 0.4.8 does, which counts a
    /// `skill_file` payload as unreadable.
    #[cfg(feature = "test-hooks")]
    reads_like_0_4_8: bool,
    /// Why the device stopped writing the domain, such as
    /// `sync_reseal_limit` (§14).
    stopped: Option<&'static str>,
    /// Whether you paused sync.
    paused: bool,
    /// Whether a pull only records states, for the matching that follows
    /// a sync without the journal (§15).
    matching: bool,
    /// The files those pulls carried, by revision, until the matching.
    cache: Bodies,
    /// The latest policy entry before an epoch entry the device hasn't
    /// accepted yet, from the page that carried it (§9, Envelopes).
    entry_hint: Option<u64>,
    /// The log entries the device required before it sent the current
    /// pull, which that pull's page owes.
    armed: BTreeSet<(bool, u64)>,
    /// The longest random wait before the device writes again other
    /// devices' records under a skipped epoch (§9).
    rewrite_wait: std::time::Duration,
    /// The longest random wait before the device signs a checkpoint that
    /// fell due (§17).
    checkpoint_wait: std::time::Duration,
    /// The restore generation of the latest `restored` frame, which every
    /// other frame is judged against (§23).
    frame_generation: Option<u64>,
    /// The restricted domain the device works in, whose part of the
    /// journal the state's fields hold for now.
    active: Option<Id>,
    /// What the device holds in memory of each restricted domain, or of
    /// the workspace domain under the active domain's key.
    parked: BTreeMap<Id, domains::Runtime>,
    /// Whether a hold ended, so the files beneath it wait to be matched.
    rematch: bool,
    /// The moves that wait for you, from the latest capture.
    reviews: Vec<MoveReview>,
    /// Whether the last look stopped because the list of typed words didn't
    /// read.
    list_unread: bool,
    /// The workspace's usage, and when the device last read it.
    usage: Option<Usage>,
    usage_checked: Option<std::time::Instant>,
    /// When the device last tried a push while the workspace was over plan.
    plan_checked: Option<std::time::Instant>,
    /// How long one round uploads attachments, or until they're up.
    upload_turn: Option<std::time::Duration>,
    /// Raised by the app when interactive work, typing, or a local edit
    /// wants an in-flight attachment transfer to yield at the next segment.
    transfer_interrupt: Option<Arc<AtomicBool>>,
    /// Server offsets of blobs created in this session that paused mid-upload,
    /// so the next turn can resume directly with `PATCH`.
    created_blobs: HashMap<Id, u64>,
    /// Whether the last round left an attachment on its way up.
    uploads_left: bool,
    /// The large attachments on their way down.
    arriving: arriving::Arriving,
    /// The push sends what you typed and uploads no attachment.
    typing_only: bool,
    /// When the device learned the largest file of the owner's plan.
    max_file_learned: Option<std::time::Instant>,
    /// When an ended sync last looked at the policy.
    access_checked: Option<std::time::Instant>,
    /// The moves you confirmed, which the next capture signs, each with
    /// the questions you said yes to.
    confirmed_moves: BTreeMap<Id, Vec<gains::Shown>>,
    /// What each file that waits for your answer at this look has in common
    /// with a copy of it, and the restricted domains its text came from.
    waiting_now: HashMap<traces::Trace, BTreeSet<(Id, Id)>>,
    /// What the running capture leaves out.
    skipped_now: Vec<Skipped>,
    /// How this device finds local changes.
    finding: Finding,
    /// How many file IDs were left when sync last asked which are gone.
    file_ids_left: usize,
    /// How long a manager's device leaves another's moves (§9).
    move_wait: std::time::Duration,
    /// The longest random wait before the device rotates a restricted
    /// domain whose rotation is pending (§9).
    rotation_wait: std::time::Duration,
    /// When the device rotates each such domain.
    rotation_due: BTreeMap<Id, std::time::Instant>,
    /// What the device holds in memory for text mode (§22).
    text: text::TextRuntime,
    /// What the device holds of presence (§23).
    presence: presence::PresenceRuntime,
    /// The longest wait before the device writes lost objects again (§14).
    restore_wait: std::time::Duration,
    /// The `blob_ref` a rewrite reuses for the bytes it signs now.
    /// The restricted domains whose envelope failed on this device, which
    /// wait for a re-wrap (§9).
    key_stops: BTreeSet<Id>,
    /// Moves the server turned out to hold already, in both domains.
    taken_pairs: Vec<state::MovePair>,
    /// Leaves the copies of moved files that Noura 0.7.1 left.
    #[cfg(feature = "test-hooks")]
    leaves_copies: bool,
    /// Seals the blob keys the journal keeps (§15).
    blob_wrap: SecretKey,
    lent_blob: Option<sync_protocol::records::BlobRef>,
    /// The domains whose page may have written files the state file
    /// doesn't map yet, each with the sequence the page reaches (§15).
    applying: BTreeMap<Id, u64>,
    /// Whether the journal takes no more saves, as a killed app writes
    /// nothing more.
    #[cfg(feature = "test-hooks")]
    saves_lost: bool,
    /// Whether the app gets killed once the next page's files reach disk.
    #[cfg(feature = "test-hooks")]
    killed_after_page: bool,
    /// Whether the app gets killed once the next page's text records reach
    /// disk, before the journal files that name them.
    #[cfg(feature = "test-hooks")]
    killed_in_group: bool,
    /// How many times the device encrypted a file under an existing blob
    /// key.
    #[cfg(feature = "test-hooks")]
    sealed_again: std::sync::atomic::AtomicUsize,
    /// When the device last asked which blobs the server misses.
    missing_checked: Option<std::time::Instant>,
    /// The objects a rewind writes again, which matching leaves alone.
    lagging: BTreeSet<Id>,
    /// Whether the engine's authorship map needs the journal's latest.
    authors_dirty: bool,
    /// The files that waited for your answer and the ones that stayed here
    /// with a chat, when sync last looked whether an answer freed a chat.
    answers_seen: (Vec<String>, Vec<String>),
    /// What the device knows of its next push: the fetch it goes after.
    sending: sending::Sending,
    /// Whether a non-paused round has completed since sync opened, turned
    /// back on, or resumed.
    caught_up: bool,
    /// Whether a push turn stopped early with more records ready to push.
    pushes_left: bool,
    /// Live progress and throughput tracker for the active sync burst.
    progress: progress::ProgressTracker,
}

/// What handling one realtime frame did (§23).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameOutcome {
    /// Other devices' records it applied.
    pub applied: usize,
    /// Whether it pulled, for a gap, a notify, a frame that failed a
    /// check or a restore generation the device hasn't seen.
    pub pulled: bool,
}

impl std::fmt::Debug for WorkspaceSync {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkspaceSync")
            .field("workspace", &self.state.workspace)
            .finish_non_exhaustive()
    }
}

/// The entries `log` requires, which the page a request brings owes.
fn wanted_entries(log: &Log) -> BTreeSet<(bool, u64)> {
    log.wanted.iter().map(|w| (w.epoch, w.number)).collect()
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn core(error: local_core::CoreError) -> SyncError {
    if error.code == "revision_conflict" {
        return SyncError::FileChanged;
    }
    super::local_failure(&error.message, &error.code)
}

/// Whether the folder at `folder` holds nothing, apart from the files the
/// system leaves in any folder.
pub fn is_empty_folder(folder: &Path) -> Result<bool, SyncError> {
    let entries = std::fs::read_dir(folder)
        .map_err(|e| super::local_failure("Noura can't read this folder.", e))?;
    Ok(entries.flatten().all(|entry| {
        matches!(
            entry.file_name().to_str(),
            Some(".DS_Store" | "desktop.ini")
        )
    }))
}

/// Sets aside in `waiting` a refusal that concerns the records in an outbox
/// and not the connection or the workspace, so the round goes on to its
/// pull (§14). The first one stands for the rest.
fn keep_waiting(
    result: Result<usize, SyncError>,
    waiting: &mut Option<SyncError>,
) -> Result<usize, SyncError> {
    match result {
        Err(SyncError::Refused { ref code, .. }) if code == "not_found" => result,
        Err(error @ (SyncError::Refused { .. } | SyncError::Check("sync_reseal_limit"))) => {
            waiting.get_or_insert(error);
            Ok(0)
        }
        result => result,
    }
}

impl WorkspaceSync {
    /// Turns sync on for the workspace that `engine` opened: creates the
    /// remote workspace named `name` in one request (its genesis, the
    /// workspace domain's first epoch, an envelope for every active card of
    /// the account and the profile), starts this folder's journal and
    /// records the folder in `registry`. The first round uploads the
    /// files.
    pub async fn turn_on(
        service: &mut SyncService,
        engine: Arc<WorkspaceEngine>,
        name: &str,
        registry: &mut Registry,
    ) -> Result<Self, SyncError> {
        let mut remote = service.create_workspace(name).await?;
        let server = service.client().base().to_owned();
        let credentials = service.credentials().clone();
        let replica = registry.connect(
            &server,
            credentials.account,
            remote.workspace,
            engine.root(),
        )?;
        let generation = service.client().restore_generation();
        let (_, profile) = profile_of(service, &mut remote).await?;
        Self::start(
            service, engine, remote, server, replica, generation, name, profile,
        )
    }

    /// Downloads the remote workspace `workspace` into the folder `engine`
    /// opened, which must be empty apart from its new `.noura` folder: the
    /// device verifies the workspace, records the folder in `registry`, and
    /// the first round pulls every file from sequence 0 (§15, §18).
    pub async fn download(
        service: &mut SyncService,
        engine: Arc<WorkspaceEngine>,
        workspace: Id,
        registry: &mut Registry,
    ) -> Result<Self, SyncError> {
        let listing = engine.synced_listing().map_err(core)?;
        if !listing.files.is_empty() {
            return Err(SyncError::Invalid(
                "Choose an empty folder to download the workspace into.".into(),
            ));
        }
        // A new device takes the current epoch alone, and older ones only
        // once something it reads names one (§18, step 1).
        let mut remote = service.open_workspace_current(workspace).await?;
        let (name, profile) = profile_of(service, &mut remote).await?;
        let server = service.client().base().to_owned();
        let credentials = service.credentials().clone();
        let replica = registry.connect(&server, credentials.account, workspace, engine.root())?;
        let generation = service.client().restore_generation();
        let mut sync = Self::start(
            service, engine, remote, server, replica, generation, &name, profile,
        )?;
        // A new device loads the domain from its latest checkpoint (§18).
        sync.state.bootstrap = true;
        sync.save()?;
        Ok(sync)
    }

    #[allow(clippy::too_many_arguments)]
    fn start(
        service: &mut SyncService,
        engine: Arc<WorkspaceEngine>,
        remote: RemoteWorkspace,
        server: String,
        replica: Id,
        generation: u64,
        name: &str,
        profile: Option<ProfileMark>,
    ) -> Result<Self, SyncError> {
        let credentials = service.credentials().clone();
        let secrets = service.secrets.clone();
        let device = credentials.keys.device();
        let journal = Journal::open(engine.root(), &device, &*secrets)?;
        let mut mark = Mark::read(&*secrets, &device, &remote.workspace)?.unwrap_or_default();
        let next = mark.start().get(&remote.domain).copied().unwrap_or(1);
        // A journal that starts here has nothing older to compare.
        mark.compared_generation = generation;
        mark.stopped = false;
        // The new block is on the store before anything signs in it (§14).
        mark.write(&*secrets, &device, &remote.workspace)?;
        let owner = remote
            .policy
            .head_snapshot()
            .members
            .get(&credentials.account)
            .is_some_and(|m| m.role == sync_protocol::records::Role::Owner);
        let state = State {
            version: state::VERSION,
            replica,
            server,
            account: credentials.account,
            workspace: remote.workspace,
            domain: remote.domain,
            generation,
            deleted_away: Vec::new(),
            seen_unread: BTreeSet::new(),
            file_ids: BTreeMap::new(),
            missing: BTreeMap::new(),
            policy: policy_changes(&remote.policy),
            epochs: remote.epochs_oldest_first().into_iter().cloned().collect(),
            envelope: remote.envelope.clone(),
            name: name.to_owned(),
            profile,
            log: Log::new(remote.domain),
            own: Own {
                next,
                head: None,
                acked: None,
            },
            objects: Default::default(),
            outbox: Vec::new(),
            unreadable: Vec::new(),
            held: BTreeMap::new(),
            last_success: None,
            held_roots: Vec::new(),
            ended_text: BTreeSet::new(),
            roots: Vec::new(),
            restricted: BTreeMap::new(),
            archived: Vec::new(),
            refused: Vec::new(),
            removal_hold: false,
            removal_over_limit: false,
            ended_epochs: Vec::new(),
            ended_envelopes: Vec::new(),
            rewrite_epochs: Vec::new(),
            rewrite_others: Vec::new(),
            rewrite_due: 0,
            profile_recheck: false,
            ended: None,
            deferred_moves: BTreeMap::new(),
            moved_away: Vec::new(),
            move_due: BTreeMap::new(),
            crossing: BTreeMap::new(),
            gone_at: BTreeMap::new(),
            wanted: BTreeSet::new(),
            moved_in: Vec::new(),
            chats_checked: BTreeSet::new(),
            bootstrap: false,
            bootstrap_progress: None,
            waiting_for_space: BTreeSet::new(),
            over_plan: false,
            max_file: None,
            restore: restore::Restore {
                owner,
                ..Default::default()
            },
            parts: Default::default(),
        };
        // A device accepts no policy head or epoch below its mark, also
        // when it starts again without a journal (§15).
        let epochs = BTreeMap::from([(
            state.domain,
            state.epochs.last().map_or(0, |e| e.body.epoch),
        )]);
        let revision = state.policy.last().map_or(0, |c| c.body.revision);
        if mark.above(revision, &epochs) {
            return Err(SyncError::Check("sync_policy_rollback"));
        }
        let keys = remote.keys.clone();
        let mut state = state;
        state.log.wanted = Vec::new();
        let blob_wrap = blob_wrap_key(&*secrets, &device, &state.workspace)?;
        let mut sync = Self {
            blob_wrap,
            engine,
            journal,
            saved: saved::Saved::default(),
            state,
            mark,
            credentials,
            secrets,
            keys,
            remote: Some(remote),
            skipped: Vec::new(),
            stopped: None,
            paused: false,
            matching: false,
            rewrite_wait: REWRITE_WAIT,
            checkpoint_wait: CHECKPOINT_WAIT,
            cache: BTreeMap::new(),
            entry_hint: None,
            armed: BTreeSet::new(),
            frame_generation: None,
            restore_wait: restore::REWRITE_WAIT,
            lent_blob: None,
            applying: BTreeMap::new(),
            #[cfg(feature = "test-hooks")]
            saves_lost: false,
            #[cfg(feature = "test-hooks")]
            killed_after_page: false,
            #[cfg(feature = "test-hooks")]
            killed_in_group: false,
            #[cfg(feature = "test-hooks")]
            sealed_again: Default::default(),
            missing_checked: None,
            lagging: BTreeSet::new(),
            active: None,
            parked: BTreeMap::new(),
            rematch: false,
            reviews: Vec::new(),
            list_unread: false,
            usage: None,
            usage_checked: None,
            plan_checked: None,
            upload_turn: None,
            transfer_interrupt: None,
            created_blobs: HashMap::new(),
            uploads_left: false,
            arriving: arriving::Arriving::default(),
            typing_only: false,
            max_file_learned: None,
            access_checked: None,
            confirmed_moves: BTreeMap::new(),
            waiting_now: HashMap::new(),
            skipped_now: Vec::new(),
            finding: Finding::default(),
            file_ids_left: 0,
            #[cfg(feature = "test-hooks")]
            any_path: false,
            #[cfg(feature = "test-hooks")]
            reads_like_0_4_8: false,
            move_wait: MOVE_WAIT,
            rotation_wait: super::upkeep::KEY_HOLDER_WAIT.end,
            rotation_due: BTreeMap::new(),
            key_stops: BTreeSet::new(),
            taken_pairs: Vec::new(),
            #[cfg(feature = "test-hooks")]
            leaves_copies: false,
            text: text::TextRuntime::default(),
            presence: presence::PresenceRuntime::default(),
            authors_dirty: true,
            answers_seen: Default::default(),
            sending: Default::default(),
            caught_up: false,
            pushes_left: false,
            progress: progress::ProgressTracker::default(),
        };
        sync.want_entries();
        sync.save()?;
        Ok(sync)
    }

    /// Requires, in the log, the entry of each accepted change and each
    /// known epoch that the log hasn't carried yet (§8, §9).
    fn want_entries(&mut self) {
        let first = self.first_revision();
        let log = &mut self.state.log;
        let policy_seen = log.judge.latest_policy_entry().unwrap_or(0);
        for change in &self.state.policy {
            let number = change.body.revision;
            if number < first {
                continue;
            }
            let wanted = Wanted {
                epoch: false,
                number,
                by: u64::MAX,
            };
            if number > policy_seen && !log.wanted.iter().any(|w| !w.epoch && w.number == number) {
                log.wanted.push(wanted);
            }
        }
        for epoch in &self.state.epochs {
            let number = epoch.body.epoch;
            if number > log.epoch_entries
                && !log.wanted.iter().any(|w| w.epoch && w.number == number)
            {
                log.wanted.push(Wanted {
                    epoch: true,
                    number,
                    by: u64::MAX,
                });
            }
        }
    }

    /// Opens the journal of a folder that syncs, as each start of the app
    /// does, with no network: the device can capture and sign changes into
    /// its outbox before it reaches the server. Each start raises the
    /// counter reservation by one block (§14). A journal whose keyed hash
    /// fails, or that lies below the credential store's mark, reports
    /// `sync_journal_rollback`; a journal that holds another replica ID
    /// than `registry` gives this folder doesn't sync until you connect it
    /// (§15).
    pub fn open(
        engine: Arc<WorkspaceEngine>,
        credentials: DeviceCredentials,
        secrets: Secrets,
        registry: &Registry,
    ) -> Result<Self, SyncError> {
        let entry = registry
            .of_folder(engine.root())
            .ok_or_else(|| SyncError::Invalid("this folder doesn't sync".into()))?
            .clone();
        if entry.deleted {
            return Err(SyncError::Invalid(
                "this workspace's synced copy was deleted".into(),
            ));
        }
        if !entry.on {
            return Err(SyncError::Invalid("sync is off for this folder".into()));
        }
        if restore::lost_with_its_server(&entry, &credentials, &*secrets)?.is_some() {
            return Err(SyncError::Check("sync_restore_lost"));
        }
        let device = credentials.keys.device();
        let journal = Journal::open(engine.root(), &device, &*secrets)?;
        // Without a journal, only the ID tells that this is the workspace
        // that synced here, and not a new one in its place.
        let lost = match entry.local {
            Some(_) => "sync_journal_lost",
            None => "sync_folder_not_connected",
        };
        let (state, saved) = saved::Saved::load(&journal)?.ok_or(SyncError::Check(lost))?;
        if state.replica != entry.replica || state.workspace != entry.workspace {
            return Err(SyncError::Check("sync_folder_not_connected"));
        }
        let mut mark = Mark::read(&*secrets, &device, &state.workspace)?.unwrap_or_default();
        let mut epochs: BTreeMap<Id, u64> = BTreeMap::from([(
            state.domain,
            state.epochs.last().map_or(0, |e| e.body.epoch),
        )]);
        for (domain, frame) in &state.restricted {
            epochs.insert(*domain, frame.epochs.last().map_or(0, |e| e.body.epoch));
        }
        let revision = state.policy.last().map_or(0, |c| c.body.revision);
        let checkpoint_seq = state
            .log
            .checkpoints
            .accepted
            .as_ref()
            .map_or(0, |a| a.record.body.covered_seq);
        if mark.above(revision, &epochs)
            || mark
                .domains
                .get(&state.domain)
                .is_some_and(|d| d.checkpoint_seq > checkpoint_seq)
        {
            return Err(SyncError::Check("sync_journal_rollback"));
        }
        let next = mark.start();
        mark.write(&*secrets, &device, &state.workspace)?;
        let journal_applying = journal.read(journal::APPLYING_FILE)?.unwrap_or_default();
        let blob_wrap = blob_wrap_key(&*secrets, &device, &state.workspace)?;
        let mut sync = Self {
            blob_wrap,
            engine,
            journal,
            saved,
            keys: BTreeMap::new(),
            mark,
            credentials,
            secrets,
            remote: None,
            skipped: Vec::new(),
            stopped: None,
            paused: entry.paused,
            matching: false,
            rewrite_wait: REWRITE_WAIT,
            checkpoint_wait: CHECKPOINT_WAIT,
            cache: BTreeMap::new(),
            entry_hint: None,
            armed: BTreeSet::new(),
            frame_generation: None,
            restore_wait: restore::REWRITE_WAIT,
            lent_blob: None,
            applying: journal_applying,
            #[cfg(feature = "test-hooks")]
            saves_lost: false,
            #[cfg(feature = "test-hooks")]
            killed_after_page: false,
            #[cfg(feature = "test-hooks")]
            killed_in_group: false,
            #[cfg(feature = "test-hooks")]
            sealed_again: Default::default(),
            missing_checked: None,
            lagging: BTreeSet::new(),
            active: None,
            parked: BTreeMap::new(),
            rematch: false,
            reviews: Vec::new(),
            list_unread: false,
            usage: None,
            usage_checked: None,
            plan_checked: None,
            upload_turn: None,
            transfer_interrupt: None,
            created_blobs: HashMap::new(),
            uploads_left: false,
            arriving: arriving::Arriving::default(),
            typing_only: false,
            max_file_learned: None,
            access_checked: None,
            confirmed_moves: BTreeMap::new(),
            waiting_now: HashMap::new(),
            skipped_now: Vec::new(),
            finding: Finding::default(),
            file_ids_left: 0,
            #[cfg(feature = "test-hooks")]
            any_path: false,
            #[cfg(feature = "test-hooks")]
            reads_like_0_4_8: false,
            move_wait: MOVE_WAIT,
            rotation_wait: super::upkeep::KEY_HOLDER_WAIT.end,
            rotation_due: BTreeMap::new(),
            key_stops: BTreeSet::new(),
            taken_pairs: Vec::new(),
            #[cfg(feature = "test-hooks")]
            leaves_copies: false,
            text: text::TextRuntime::default(),
            presence: presence::PresenceRuntime::default(),
            state,
            authors_dirty: true,
            answers_seen: Default::default(),
            sending: Default::default(),
            caught_up: false,
            pushes_left: false,
            progress: progress::ProgressTracker::default(),
        };
        if let Some(next) = next.get(&sync.state.domain) {
            sync.state.own.next = sync.state.own.next.max(*next);
        }
        sync.keys = sync.offline_keys()?;
        for domain in sync.state.restricted.keys().copied().collect::<Vec<_>>() {
            sync.swap_domain(domain);
            if let Some(next) = next.get(&domain) {
                sync.state.own.next = sync.state.own.next.max(*next);
            }
            let keys = sync.offline_keys();
            if let Ok(keys) = &keys {
                sync.keys = keys.clone();
            }
            sync.swap_domain(domain);
            keys?;
        }
        sync.reconcile_text()?;
        sync.find_unsettled()?;
        sync.find_sent();
        sync.save()?;
        Ok(sync)
    }

    /// The epoch keys from the journal alone: this device's envelope of the
    /// latest epoch, unwrapped with its X-Wing secret and checked against
    /// the record's `key_check`, and every earlier key through lineage.
    fn offline_keys(&self) -> Result<BTreeMap<u64, SecretKey>, SyncError> {
        let (Some(latest), Some(envelope)) = (self.state.epochs.last(), &self.state.envelope)
        else {
            return Ok(BTreeMap::new());
        };
        let card = self.credentials.card();
        let key = unwrap(&envelope.body, &self.credentials.keys, &card)
            .map_err(|_| SyncError::Check("sync_key_mismatch"))?;
        if envelope.body.epoch != latest.body.epoch || !key_matches(&latest.body, &key) {
            return Err(SyncError::Check("sync_key_mismatch"));
        }
        let newest_first: Vec<_> = self.state.epochs.iter().rev().cloned().collect();
        let mut keys = BTreeMap::from([(latest.body.epoch, key.clone())]);
        // Lineage reaches the older keys when the chain is unbroken.
        if let Ok(derived) = walk_lineage(&newest_first, &key) {
            for (record, key) in newest_first.iter().zip(derived) {
                keys.insert(record.body.epoch, key);
            }
        }
        self.ended_keys(&mut keys);
        Ok(keys)
    }

    /// Adds the keys of the epochs a replacement ended that this device
    /// accepted: each kept envelope's, and those its lineage reaches. An
    /// envelope that no longer opens leaves the records under it to the
    /// server's next answer, and the domain goes on.
    fn ended_keys(&self, keys: &mut BTreeMap<u64, SecretKey>) {
        let card = self.credentials.card();
        let records = || self.state.ended_epochs.iter().chain(&self.state.epochs);
        for envelope in &self.state.ended_envelopes {
            let Some(mut record) = records().find(|e| e.body.epoch == envelope.body.epoch) else {
                continue;
            };
            let Ok(mut key) = unwrap(&envelope.body, &self.credentials.keys, &card) else {
                continue;
            };
            if !key_matches(&record.body, &key) {
                continue;
            }
            keys.insert(record.body.epoch, key.clone());
            while let Some(older) = records().find(|e| e.digest() == record.body.previous) {
                let Ok(derived) = open_lineage(&record.body, &key) else {
                    break;
                };
                if !key_matches(&older.body, &derived) {
                    break;
                }
                keys.entry(older.body.epoch).or_insert(derived.clone());
                (record, key) = (older, derived);
            }
        }
    }

    /// The workspace this folder syncs.
    pub fn workspace(&self) -> Id {
        self.state.workspace
    }

    /// The workspace domain, which holds this folder's files.
    pub fn domain(&self) -> Id {
        self.state.domain
    }

    /// This device.
    pub fn device(&self) -> Id {
        self.credentials.keys.device()
    }

    /// The object whose file sits at `path` on this device.
    pub fn rid_at(&self, path: &str) -> Option<Id> {
        self.state
            .objects
            .iter()
            .find(|(_, o)| o.local.as_ref().is_some_and(|l| l.path == path))
            .map(|(rid, _)| *rid)
    }

    /// Where `rid`'s file sits on this device, or the path its live state
    /// names when it has none here.
    pub fn local_path(&self, rid: &Id) -> Option<String> {
        let object = self.state.objects.get(rid)?;
        object.local.as_ref().map(|l| l.path.clone()).or_else(|| {
            object
                .states
                .values()
                .filter_map(|s| s.content.as_ref())
                .find(|c| !c.delete)
                .map(|c| c.path.clone())
        })
    }

    /// The digest of `rid`'s current state operation as this device holds
    /// it, for tests that must decide which of two colliding objects yields
    /// its path (§16).
    #[cfg(feature = "test-hooks")]
    pub fn state_digest(&self, rid: &Id) -> Option<Digest> {
        let object = self.state.objects.get(rid)?;
        object.states.get(&object.base?).map(|state| state.digest)
    }

    /// The workspace domain's cursor: the log position through which the
    /// device applied every record (§15).
    pub fn cursor(&self) -> u64 {
        self.state.log.cursor
    }

    /// The workspace's name, from its profile.
    pub fn name(&self) -> &str {
        &self.state.name
    }

    /// The folder's engine.
    pub fn engine(&self) -> &Arc<WorkspaceEngine> {
        &self.engine
    }

    /// The verified remote workspace, once the device reached the server.
    pub fn remote_mut(&mut self) -> Option<&mut RemoteWorkspace> {
        self.remote.as_mut()
    }

    /// What Settings shows.
    pub fn status(&self) -> Status {
        let pending = self.pending_count();
        let syncing = self.is_syncing();
        Status {
            name: self.state.name.clone(),
            pending,
            waiting_for_space: self.state.waiting_for_space.len(),
            over_plan: self.state.over_plan,
            max_file: self.state.max_file,
            restore_lost: self.state.restore.lost.clone(),
            rollback: self.state.restore.rollback.clone(),
            restored: self.state.restore.alerted,
            to_review: self.state.restore.to_review.clone(),
            chain_gap: self.state.restore.gap,
            owner: self.state.restore.owner,
            written_again: self.state.restore.written_again.clone(),
            conflicts: self.conflicts().len(),
            skipped: self.skipped.clone(),
            last_success: self.state.last_success,
            unreadable: self.state.unreadable.len(),
            held: self.state.held.len(),
            held_roots: self.state.held_roots.len(),
            archived: self.state.archived.len(),
            refused: self.state.refused.len(),
            ended: self.state.ended.clone(),
            deleted_away: self.state.deleted_away.len(),
            usage: self.usage,
            syncing,
            progress: (syncing || pending > 0)
                .then(|| self.progress.snapshot())
                .flatten(),
        }
    }

    /// Registers a live progress sink that receives updates during rounds.
    pub fn set_progress_sink(&mut self, sink: Option<ProgressSink>) {
        self.progress.set_sink(sink);
    }

    fn pending_count(&self) -> usize {
        self.state.outbox.len()
            + self
                .state
                .restricted
                .values()
                .map(|f| f.outbox.len())
                .sum::<usize>()
    }

    fn more_pages_to_pull(&self) -> bool {
        let main_behind = self.state.bootstrap
            || (!self.sending.unread && self.state.log.cursor < self.state.log.head);
        let restricted_behind = self.loaded_domains().iter().any(|domain| {
            let frame = &self.state.restricted[domain];
            !self.key_stops.contains(domain)
                && !self.sending.keyless.contains(domain)
                && (frame.bootstrap || frame.log.cursor < frame.log.head)
        });
        main_behind || restricted_behind
    }

    fn is_syncing(&self) -> bool {
        if self.paused || self.halted() || self.state.ended.is_some() || self.stopped.is_some() {
            return false;
        }
        !self.caught_up
            || self.files_on_their_way()
            || self.more_pages_to_pull()
            || self.pushes_left
    }

    /// Whether sync has catch-up or transfer work that shouldn't wait for
    /// the next idle poll.
    pub(crate) fn needs_round(&self) -> bool {
        if self.paused
            || self.halted()
            || self.state.ended.is_some()
            || self.stopped.is_some()
            || self.state.removal_hold
            || self.over_plan_waits()
        {
            return false;
        }
        !self.caught_up
            || self.files_on_their_way()
            || self.more_pages_to_pull()
            || self.pushes_left
    }

    /// Whether the server's restore generation rose past what this workspace
    /// last compared, so the next round should run immediately rather than
    /// waiting on an earlier realtime channel.
    pub(crate) fn generation_changed(&self, service: &mut SyncService) -> bool {
        service.client().restore_generation() > self.state.generation
    }

    /// Remaining outbox records and un-uploaded bytes across all domains.
    pub(super) fn remaining_upload_work(&self) -> (usize, u64) {
        let mut files = 0usize;
        let mut bytes = 0u64;
        for outgoing in self
            .state
            .outbox
            .iter()
            .chain(self.state.restricted.values().flat_map(|f| f.outbox.iter()))
        {
            files += 1;
            bytes = bytes.saturating_add(outgoing.record.body.ciphertext.0.len() as u64);
            if let Some(blob) = &outgoing.upload
                && !outgoing.uploaded
            {
                bytes = bytes.saturating_add(
                    self.progress
                        .remaining_upload_blob_bytes(blob.blob, blob.ciphertext_length),
                );
            }
        }
        (files, bytes)
    }

    /// Files whose objects were deleted on another device while this one
    /// was away, by path (§18).
    pub fn deleted_away(&self) -> Vec<String> {
        self.state
            .deleted_away
            .iter()
            .map(|f| f.path.clone())
            .collect()
    }

    /// Confirms the deletion of a file [`Self::deleted_away`] lists.
    pub fn confirm_deleted_away(&mut self, path: &str) -> Result<(), SyncError> {
        let Some(index) = self.state.deleted_away.iter().position(|f| f.path == path) else {
            return Ok(());
        };
        let revision = self.state.deleted_away[index].revision.to_hex();
        self.engine.delete_synced(path, &revision).map_err(core)?;
        self.state.deleted_away.remove(index);
        self.save()
    }

    /// Keeps a file [`Self::deleted_away`] lists: it uploads as a new
    /// object in the next capture.
    pub fn keep_deleted_away(&mut self, path: &str) -> Result<(), SyncError> {
        self.state.deleted_away.retain(|f| f.path != path);
        self.save()
    }

    /// Reads the plan again in the next round and, if the workspace is
    /// back within it, pushes at once, as after you upgrade or keep this
    /// workspace synced (§20).
    pub fn recheck_plan(&mut self) {
        self.usage_checked = None;
        self.plan_checked = None;
    }

    /// Whether a file of `size` bytes is above the largest file the
    /// owner's plan allows, as far as this device knows (§20).
    fn above_plan(&self, size: u64) -> bool {
        self.state.max_file.is_some_and(|max| size > max)
    }

    /// Reads the account's plan (§20): for a workspace the account owns,
    /// the largest file and whether the workspace is over plan; for
    /// another, it forgets a largest file learned more than an hour ago,
    /// since only an upload tells it the owner's.
    async fn refresh_plan(&mut self, service: &mut SyncService, now: std::time::Instant) {
        let Ok(report) = service.client().account().await else {
            return;
        };
        let owned = report
            .workspaces
            .iter()
            .find(|w| w.workspace == self.state.workspace);
        if let Some(owned) = owned {
            self.state.max_file = report.max_file_bytes;
            let over = owned.state == sync_protocol::messages::OwnedState::OverPlan;
            if over && !self.state.over_plan {
                self.over_plan_now();
            }
            self.state.over_plan = over;
            if !over {
                self.plan_checked = None;
            }
            self.max_file_learned = Some(now);
        } else if self
            .max_file_learned
            .is_none_or(|at| now.duration_since(at) > MAX_FILE_REFRESH)
        {
            self.state.max_file = None;
            self.max_file_learned = Some(now);
        }
    }

    /// Reads the workspace's usage and quota, and the account's plan, at
    /// most once a minute.
    async fn refresh_usage(&mut self, service: &mut SyncService) {
        let now = std::time::Instant::now();
        if self
            .usage_checked
            .is_some_and(|at| now.duration_since(at) < USAGE_REFRESH)
        {
            return;
        }
        self.refresh_plan(service, now).await;
        if let Ok(response) = service.client().workspaces().await {
            self.usage_checked = Some(now);
            if let Some(info) = response
                .workspaces
                .iter()
                .find(|w| w.workspace == self.state.workspace)
            {
                self.usage = Some(Usage {
                    used: info.used_bytes,
                    history: info.history_bytes,
                    quota: info.quota_bytes,
                });
            }
        }
    }

    /// The records that passed every check but didn't open, each as the
    /// object, its signer and its counter (§13).
    pub fn unreadable(&self) -> Vec<(Id, Id, u64)> {
        self.state
            .unreadable
            .iter()
            .map(|u| (u.rid, u.device, u.counter))
            .collect()
    }

    /// The objects the device refuses to write, such as one at a
    /// `.noura-domain` path that no domain names as its marker (§9).
    #[cfg(feature = "test-hooks")]
    pub fn refused_objects(&self) -> &[Id] {
        &self.state.refused
    }

    /// Signs a file operation at `path` into the outbox as the client would,
    /// whatever the scanner reports, for tests that need a record the
    /// client never writes on its own.
    #[cfg(feature = "test-hooks")]
    pub fn sign_file_at(&mut self, path: &str, bytes: &[u8]) -> Result<Id, SyncError> {
        let rid = random(Id::random())?;
        self.state.objects.insert(rid, Object::default());
        let found = Found {
            file: local_core::SyncedFile {
                relative_path: path.to_owned(),
                size: bytes.len() as u64,
                modified_ns: 0,
                file_id: None,
            },
            revision: hash(bytes),
            object_id: String::new(),
            text_id: String::new(),
            bytes: Some(bytes.to_vec()),
        };
        self.sign_file(rid, Cleared::for_testing(&found, None), Vec::new())?;
        self.state.objects.get_mut(&rid).expect("signed").local = None;
        self.save()?;
        Ok(rid)
    }

    /// Signs a file operation at `path` as [`Self::sign_file_at`] does,
    /// without checking the path, as a client whose path rule is wider
    /// would. A reader whose rule refuses the path, as Noura 0.4.7 refuses
    /// `.noura/settings`, counts the record as unreadable (§13).
    #[cfg(feature = "test-hooks")]
    pub fn sign_file_at_any_path(&mut self, path: &str, bytes: &[u8]) -> Result<Id, SyncError> {
        self.any_path = true;
        let signed = self.sign_file_at(path, bytes);
        self.any_path = false;
        signed
    }

    /// Reads the records this device pulls from now on as Noura 0.4.8
    /// does, which doesn't know the `skill_file` kind and counts such a
    /// record as unreadable (§13).
    #[cfg(feature = "test-hooks")]
    pub fn read_like_0_4_8(&mut self) {
        self.reads_like_0_4_8 = true;
    }

    /// `synced` as a payload's path, once it passes §13's rules.
    fn sync_path(&self, synced: &str) -> Result<SyncPath, SyncError> {
        #[cfg(feature = "test-hooks")]
        if self.any_path {
            return serde_json::from_value(serde_json::Value::String(synced.to_owned()))
                .map_err(|_| super::bad_path("invalid_path"));
        }
        SyncPath::new(synced.to_owned()).map_err(|e| super::bad_path(e.name()))
    }

    /// Signs into the outbox an operation whose ciphertext opens under no
    /// key, as a device whose key the server can't see misuses it, for
    /// tests of unreadable records (§13).
    #[cfg(feature = "test-hooks")]
    pub fn sign_unreadable(&mut self, rid: Id) -> Result<(), SyncError> {
        let covers = self.edit_covers(&rid);
        let payload = Payload {
            rid,
            kind: PayloadKind::Delete {
                object_id: Text(String::new()),
                revision: Digest::ZERO,
                reason: DeleteReason::Deleted,
                target: None,
            },
        };
        let carried = Carried {
            path: String::new(),
            revision: Digest::ZERO,
            delete: true,
            object_id: String::new(),
            kept: None,
            blob: None,
            text: None,
            moved: None,
            told: true,
        };
        self.sign(rid, false, covers, &Sealable::delete(payload)?, carried)?;
        self.save()
    }

    /// Signs the answer to the conflict on `rid` for the whole workspace, as
    /// Noura 0.7.1 did for a file in a restricted folder.
    #[cfg(feature = "test-hooks")]
    pub fn sign_answer_like_0_7_1(&mut self, rid: Id) -> Result<(), SyncError> {
        let local = self.state.objects[&rid].local.clone();
        let found = self.found_on_disk(&local.expect("a file").path)?;
        let view: BTreeSet<OpKey> = self.live_states(&rid).into_iter().collect();
        let covers = self.covers_of(&rid, &view);
        self.sign_file(rid, Cleared::for_testing(&found, None), covers)?;
        self.save()
    }

    /// Why the device stopped writing the domain, if it did.
    pub fn stopped(&self) -> Option<&'static str> {
        self.stopped
    }

    /// Takes again whether the device holds its writes after a removal
    /// the workspace hasn't recorded and rotated past (§9); when the hold
    /// ends, the device takes the new keys first.
    pub async fn update_hold(&mut self, service: &mut SyncService) -> Result<(), SyncError> {
        let was = self.state.removal_hold;
        if was {
            // The change that records the head, and the rotation after it,
            // end the hold: the device takes the policy and keys again.
            self.refresh(service).await?;
        }
        let Some(remote) = self.remote.as_ref() else {
            return Ok(());
        };
        let hold = service.removal_hold(remote).await?;
        let changed = was != hold.held || self.state.removal_over_limit != hold.over_limit;
        self.state.removal_hold = hold.held;
        self.state.removal_over_limit = hold.over_limit;
        if changed {
            self.save()?;
        }
        Ok(())
    }

    /// Whether a removal can't be recorded here until a domain has room, so
    /// the removed card stays among its readers (§9).
    pub fn removal_over_limit(&self) -> bool {
        self.state.removal_over_limit
    }

    /// Whether the device holds its writes after it learned of a removal
    /// the workspace hasn't recorded and rotated past (§9).
    pub fn removal_hold(&self) -> bool {
        self.state.removal_hold
    }

    /// The digests of the signed records waiting for the server, in chain
    /// order.
    pub fn outbox(&self) -> Vec<Digest> {
        self.state
            .outbox
            .iter()
            .map(|o| o.record.digest())
            .collect()
    }

    /// The account that holds `device`, while the device is active here.
    pub fn account_of_device(&self, device: &Id) -> Option<Id> {
        let remote = self.remote.as_ref()?;
        remote.policy().head_snapshot().account_of(device)
    }

    /// The active devices of `account` in the workspace, as the verified
    /// policy counts them, with the signing key of each one's card.
    pub fn account_devices(
        &self,
        account: &Id,
    ) -> std::collections::BTreeMap<Id, sync_protocol::types::Key> {
        let Some(remote) = self.remote.as_ref() else {
            return std::collections::BTreeMap::new();
        };
        let snapshot = remote.policy().head_snapshot();
        snapshot
            .devices
            .iter()
            .filter(|(device, _)| snapshot.account_of(device).as_ref() == Some(account))
            .map(|(device, active)| (*device, active.card.signing_public))
            .collect()
    }

    /// The account's active cards in the workspace's accepted policy,
    /// with each device's full card for wrapping blob keys.
    pub fn account_cards(
        &self,
        account: &Id,
    ) -> std::collections::BTreeMap<Id, sync_protocol::records::Card> {
        let Some(remote) = self.remote.as_ref() else {
            return std::collections::BTreeMap::new();
        };
        let snapshot = remote.policy().head_snapshot();
        snapshot
            .devices
            .iter()
            .filter(|(device, _)| snapshot.account_of(device).as_ref() == Some(account))
            .map(|(device, active)| (*device, active.card.clone()))
            .collect()
    }

    /// The accepted policy head's revision.
    pub fn policy_revision(&self) -> u64 {
        self.accepted_revision()
    }

    /// Whether you paused sync for this folder.
    pub fn paused(&self) -> bool {
        self.paused
    }

    /// Pauses or resumes sync: while paused, rounds capture changes into
    /// the outbox and send nothing; the pause holds across relaunch, and
    /// the round after Resume uploads what queued.
    pub fn set_paused(&mut self, registry: &mut Registry, paused: bool) -> Result<(), SyncError> {
        registry.update(
            &self.state.server,
            &self.state.account,
            &self.state.workspace,
            |entry| entry.paused = paused,
        )?;
        self.paused = paused;
        if paused {
            self.progress.reset();
        } else {
            self.caught_up = false;
        }
        Ok(())
    }

    /// Turns sync off for this folder: no more traffic, and every file stays
    /// in place and editable. The journal stays, so turning sync on again
    /// with [`WorkspaceSync::turn_on_again`] continues the same remote
    /// workspace.
    pub fn turn_off(self, registry: &mut Registry) -> Result<(), SyncError> {
        let owner = self.state.restore.owner;
        registry.update(
            &self.state.server,
            &self.state.account,
            &self.state.workspace,
            |entry| {
                entry.on = false;
                entry.owner = owner;
            },
        )
    }

    /// Deletes this workspace's synced copy from the server and marks its
    /// registry entry deleted. It creates no replacement workspace, changes
    /// no file in the folder or `.noura/sync/`, and leaves the caller to
    /// drop this sync. A server `not_found` counts as already deleted.
    pub async fn delete_synced(
        &self,
        service: &mut SyncService,
        registry: &mut Registry,
    ) -> Result<(), SyncError> {
        close_workspace_copy(service, self.state.workspace).await?;
        registry.update(
            &self.state.server,
            &self.state.account,
            &self.state.workspace,
            |entry| {
                entry.deleted = true;
                entry.on = false;
                entry.paused = false;
                entry.owner = true;
            },
        )?;
        Ok(())
    }

    /// Deletes the synced copy of a folder whose sync you turned off, from
    /// its registry entry alone. A server `not_found` counts as already
    /// deleted.
    pub async fn delete_turned_off(
        service: &mut SyncService,
        registry: &mut Registry,
        entry: &crate::sync::registry::SyncedFolder,
    ) -> Result<(), SyncError> {
        close_workspace_copy(service, entry.workspace).await?;
        registry.update(&entry.server, &entry.account, &entry.workspace, |entry| {
            entry.deleted = true;
            entry.on = false;
            entry.paused = false;
        })?;
        Ok(())
    }

    /// Turns sync on again for a folder whose sync you turned off, as
    /// [`WorkspaceSync::open`] does at each start.
    pub fn turn_on_again(
        engine: Arc<WorkspaceEngine>,
        credentials: DeviceCredentials,
        secrets: Secrets,
        registry: &mut Registry,
    ) -> Result<Self, SyncError> {
        let entry = registry
            .of_folder(engine.root())
            .ok_or_else(|| SyncError::Invalid("this folder doesn't sync".into()))?
            .clone();
        if entry.deleted {
            return Err(SyncError::Invalid(
                "this workspace's synced copy was deleted".into(),
            ));
        }
        registry.update(&entry.server, &entry.account, &entry.workspace, |e| {
            e.on = true
        })?;
        Self::open(engine, credentials, secrets, registry)
    }

    /// Makes every later save fail and lets go of the journal's lock, so
    /// what the device does next reaches the disk the way it does for an
    /// app killed before its next save, and a test can start another.
    #[cfg(feature = "test-hooks")]
    pub fn lose_saves(&mut self) {
        self.saves_lost = true;
        self.journal.release();
    }

    /// Leaves copies of moved files, and looks for none, as Noura 0.7.1
    /// does.
    #[cfg(feature = "test-hooks")]
    pub fn leave_copies_for_testing(&mut self) {
        self.leaves_copies = true;
    }

    /// How many file IDs the journal lists beside those of its files.
    #[cfg(feature = "test-hooks")]
    pub fn listed_file_ids(&self) -> usize {
        self.state.file_ids.values().map(Vec::len).sum()
    }

    /// Drops the file IDs the journal keeps, as a journal has none that an
    /// older version wrote on Windows or Linux.
    #[cfg(feature = "test-hooks")]
    pub fn forget_file_ids(&mut self) {
        let rids: Vec<Id> = self.state.objects.keys().copied().collect();
        for rid in rids {
            let object = self.state.objects.get_mut(&rid);
            if let Some(local) = object.and_then(|o| o.local.as_mut()) {
                local.file_id = None;
            }
        }
        for local in self.state.crossing.values_mut() {
            local.file_id = None;
        }
        self.state.file_ids.clear();
    }

    /// How many times the device encrypted a file under an existing blob
    /// key.
    #[cfg(feature = "test-hooks")]
    pub fn sealed_again(&self) -> usize {
        self.sealed_again.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Uploads the blobs the server lacks, as a round does after a capture.
    #[cfg(feature = "test-hooks")]
    pub async fn upload_missing_for_testing(
        &mut self,
        service: &mut SyncService,
    ) -> Result<usize, SyncError> {
        self.upload_missing(service, false).await
    }

    /// Every blob key this device can reach at rest, for a test that looks
    /// for them in the folder.
    #[cfg(feature = "test-hooks")]
    pub fn blob_keys_for_testing(&self) -> Vec<SecretKey> {
        let kept = self
            .state
            .objects
            .values()
            .flat_map(|object| object.states.values())
            .filter_map(|state| state.content.as_ref()?.blob.as_ref()?.open(&self.blob_wrap));
        let listed = self.state.outbox.iter().filter_map(|outgoing| {
            self.blob_of_record(&outgoing.record, outgoing.upload.as_ref()?)
        });
        kept.chain(listed).map(|blob| blob.blob_key).collect()
    }

    /// Takes the policy and keys, saves and stops there, as an app that
    /// quits between accepting an epoch and its next push does.
    #[cfg(feature = "test-hooks")]
    pub async fn refresh_for_testing(
        &mut self,
        service: &mut SyncService,
    ) -> Result<(), SyncError> {
        self.refresh(service).await?;
        self.save()
    }

    /// Kills the app, as [`Self::lose_saves`] does, once the next page's
    /// or bootstrap bucket's files reach disk.
    #[cfg(feature = "test-hooks")]
    pub fn kill_after_page(&mut self) {
        self.killed_after_page = true;
    }

    /// Kills the app, as far as its journal shows, once the next page's
    /// text records reach disk, before the journal files that name them.
    #[cfg(feature = "test-hooks")]
    pub fn kill_in_group(&mut self) {
        self.killed_in_group = true;
    }

    /// The account of the device `device`, from the workspace policy or
    /// this device's own credentials.
    fn author_account(&self, device: &Id) -> Option<Id> {
        if *device == self.credentials.keys.device() {
            return Some(self.credentials.account);
        }
        self.remote
            .as_ref()
            .and_then(|remote| remote.policy.head_snapshot().account_of(device))
    }

    /// Hands the engine what the journal knows of file authors, workspace
    /// members and domain readers, for the Rule of Two, and which files
    /// belong to a restricted folder.
    fn publish_authors(&mut self) {
        use sync_protocol::records::PolicyKind;
        let own = self.credentials.account.to_hex();
        let short = |id: &Id| -> String { id.to_hex().chars().take(8).collect() };
        let mut members: BTreeMap<Id, String> = BTreeMap::new();
        let mut domains: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
        for change in &self.state.policy {
            let change = &change.body;
            match &change.kind {
                PolicyKind::Genesis { .. } => {
                    for head in change.heads.iter() {
                        members.insert(head.account, String::new());
                    }
                }
                PolicyKind::AddMember { account, .. } => {
                    members.insert(*account, String::new());
                }
                PolicyKind::RemoveMember { account } => {
                    members.remove(account);
                }
                PolicyKind::CreateDomain { domain, access, .. } => {
                    domains.insert(*domain, access.iter().map(|grant| grant.account).collect());
                }
                PolicyKind::SetAccess { domain, access } => {
                    domains.insert(*domain, access.iter().map(|grant| grant.account).collect());
                }
                PolicyKind::DeleteDomain { domain } => {
                    domains.remove(domain);
                }
                _ => {}
            }
        }
        let mut ids: BTreeSet<Id> = members.keys().copied().collect();
        for readers in domains.values() {
            ids.extend(readers.iter().copied());
        }
        let person = |account: Id| local_core::Person {
            account: account.to_hex(),
            label: if account.to_hex() == own {
                "You".to_owned()
            } else {
                format!("Account {}", short(&account))
            },
        };
        let people: Vec<local_core::Person> = ids.into_iter().map(person).collect();
        let domain_readers: Vec<(String, Vec<local_core::Person>)> = domains
            .into_iter()
            .map(|(domain, readers)| (domain.to_hex(), readers.into_iter().map(person).collect()))
            .collect();
        let files: Vec<(String, String, Option<String>)> = self
            .state
            .objects
            .values()
            .filter_map(|object| {
                let local = object.local.as_ref()?;
                Some((
                    local.path.clone(),
                    local.revision.to_hex(),
                    object.author.map(|account| account.to_hex()),
                ))
            })
            .collect();
        self.engine
            .set_sync_people(true, Some(own), people, domain_readers);
        self.engine.set_file_authors(files);
        self.engine.set_restricted_files(self.restricted_files());
        self.authors_dirty = false;
    }

    /// Writes the journal, with the workspace domain's part in its place
    /// wherever the device works.
    fn save(&mut self) -> Result<(), SyncError> {
        let Some(active) = self.active else {
            return self.save_here();
        };
        self.swap_domain(active);
        let saved = self.save_here();
        self.swap_domain(active);
        saved
    }

    fn save_here(&mut self) -> Result<(), SyncError> {
        #[cfg(feature = "test-hooks")]
        if self.saves_lost {
            return Err(SyncError::Invalid("the app was killed".into()));
        }
        self.saved.save(&self.journal, &mut self.state)?;
        self.forget_ended_text();
        if self.authors_dirty {
            self.publish_authors();
        }
        // An approval offer anchors the latest accepted checkpoint (§10).
        let accepted = self
            .state
            .log
            .checkpoints
            .accepted
            .as_ref()
            .map(|a| (a.record.body.covered_seq, a.record.digest()));
        if let (Some(remote), Some((covered_seq, checkpoint))) = (self.remote.as_mut(), accepted) {
            remote.checkpoint = Some((
                sync_protocol::records::CheckpointAnchor {
                    domain: self.state.domain,
                    covered_seq,
                    checkpoint,
                },
                self.state.generation,
            ));
        }
        // The mark follows the journal, never ahead of it (§15).
        let revision = self.state.policy.last().map_or(0, |c| c.body.revision);
        let head = self
            .state
            .policy
            .last()
            .map_or(Digest::ZERO, |c| c.digest());
        let domain = self.mark.domains.entry(self.state.domain).or_default();
        let (epoch, record) = self
            .state
            .epochs
            .last()
            .map_or((0, Digest::ZERO), |e| (e.body.epoch, e.digest()));
        let (checkpoint_seq, checkpoint) = accepted.unwrap_or((0, Digest::ZERO));
        if revision != self.mark.policy_revision
            || epoch != domain.epoch
            || checkpoint_seq > domain.checkpoint_seq
        {
            domain.epoch = epoch;
            domain.epoch_record = record;
            if checkpoint_seq > domain.checkpoint_seq {
                domain.checkpoint_seq = checkpoint_seq;
                domain.checkpoint = checkpoint;
                domain.checkpoint_generation = self.state.generation;
            }
            self.mark.policy_revision = revision;
            self.mark.policy_head = head;
            self.mark.write(
                &*self.secrets,
                &self.credentials.keys.device(),
                &self.state.workspace,
            )?;
        }
        // Each restricted domain's latest epoch and checkpoint (§15).
        let mut moved = false;
        for (id, frame) in &self.state.restricted {
            let domain = self.mark.domains.entry(*id).or_default();
            let (epoch, record) = frame
                .epochs
                .last()
                .map_or((0, Digest::ZERO), |e| (e.body.epoch, e.digest()));
            if epoch != domain.epoch {
                domain.epoch = epoch;
                domain.epoch_record = record;
                moved = true;
            }
            if let Some(accepted) = &frame.log.checkpoints.accepted {
                let covered = accepted.record.body.covered_seq;
                if covered > domain.checkpoint_seq {
                    domain.checkpoint_seq = covered;
                    domain.checkpoint = accepted.record.digest();
                    domain.checkpoint_generation = self.state.generation;
                    moved = true;
                }
            }
        }
        if moved {
            self.mark.write(
                &*self.secrets,
                &self.credentials.keys.device(),
                &self.state.workspace,
            )?;
        }
        Ok(())
    }

    /// One round: captures local changes into the outbox, connects when it
    /// hasn't yet, pushes the outbox, and pulls once, waiting up to
    /// `wait_seconds` for new records.
    pub async fn round(
        &mut self,
        service: &mut SyncService,
        wait_seconds: u32,
    ) -> Result<Round, SyncError> {
        Box::pin(self.round_until(service, wait_seconds, &tokio::sync::Notify::new())).await
    }

    /// A [`round`](Self::round) whose pull stops waiting once `wake` is
    /// notified and asks again without waiting, so a local change or
    /// something you did gets the next round at once rather than after the
    /// wait. Only the pull's wait ends early; a push in flight always
    /// finishes.
    pub async fn round_until(
        &mut self,
        service: &mut SyncService,
        wait_seconds: u32,
        wake: &tokio::sync::Notify,
    ) -> Result<Round, SyncError> {
        let round = Box::pin(self.gated_round(service, wait_seconds, wake)).await;
        // However the round ended, a note that nothing signs any more hands
        // what you type back to its file.
        self.leave_unsignable_notes();
        round
    }

    async fn gated_round(
        &mut self,
        service: &mut SyncService,
        wait_seconds: u32,
        wake: &tokio::sync::Notify,
    ) -> Result<Round, SyncError> {
        // A change took this device's access: nothing more goes out or
        // comes in, and the files stay as they are (§15).
        if self.state.ended.is_some() && !self.access_returned(service).await {
            self.progress.reset();
            return Ok(Round::default());
        }
        // A stopped workspace keeps its files and does nothing (§14).
        let gate = self.restore_gate(service).await;
        match gate {
            Ok(true) => {}
            Ok(false) => {
                self.progress.reset();
                return Ok(Round::default());
            }
            Err(error) => {
                self.note_failure(error.clone_check())?;
                return Err(error);
            }
        }
        match Box::pin(self.running_round(service, wait_seconds, wake)).await {
            // The round met a new generation: the next one compares.
            Err(SyncError::Check("sync_restore_generation")) => {
                match self.restore_gate(service).await {
                    Ok(_) => Ok(Round::default()),
                    Err(error) => Err(error),
                }
            }
            Err(SyncError::Refused {
                code,
                status,
                detail,
            }) if code == "not_found" => {
                if self.note_closed(service).await? {
                    return Ok(Round::default());
                }
                Err(SyncError::Refused {
                    code,
                    status,
                    detail,
                })
            }
            Err(error) => {
                self.note_failure(error.clone_check())?;
                Err(error)
            }
            round => round,
        }
    }

    async fn running_round(
        &mut self,
        service: &mut SyncService,
        wait_seconds: u32,
        wake: &tokio::sync::Notify,
    ) -> Result<Round, SyncError> {
        self.refuse_missing_folder()?;
        if self.paused {
            let captured = self.capture()?;
            return Ok(Round {
                captured,
                ..Round::default()
            });
        }
        if !self.caught_up {
            self.progress.begin_checking();
        }
        let online = async {
            if self.remote.is_none() {
                Box::pin(self.connect(service)).await?;
            }
            Box::pin(self.update_hold(service)).await?;
            Box::pin(self.sync_domains(service)).await
        }
        .await;
        if let Err(error) = online {
            // Offline, changes still enter the outbox. Fetches that failed
            // before that say nothing about the next one.
            self.sending.failed = 0;
            self.capture()?;
            return Err(error);
        }
        // The device reconciles a domain before it writes there again. It
        // checks each object once more just before it signs (§14).
        let looked = if self.rewrites_pending() {
            if self.rewrites_due() {
                Box::pin(self.pull_until(service, 0, wake)).await?;
            }
            self.write_again_due()
        } else {
            self.capture()
        };
        // A refusal that waits costs this round its push, not its pull (§14).
        let mut waiting = None;
        let mut captured = match looked {
            // While the list of typed words doesn't read, nothing goes out.
            // What comes in holds none of them, so it arrives (§9).
            Err(error) if self.list_unread => {
                waiting = Some(error);
                0
            }
            looked => looked?,
        };
        let stopped = waiting.is_some();
        let wait_seconds = if stopped { 0 } else { wait_seconds };
        let mut pushed = 0;
        if !stopped {
            if self.has_records_to_send() {
                let (files, bytes) = self.remaining_upload_work();
                self.progress.sync_uploads(files, bytes);
            }
            // Someone may have restricted a folder since this device last
            // fetched, however short that was ago (§9).
            self.look_again();
            pushed = Box::pin(self.push_each(service, &mut waiting)).await?;
        }
        // A blob the server's check marks missing later still comes back.
        if self.state.restore.alerted.is_some()
            || self
                .missing_checked
                .is_none_or(|at| at.elapsed() >= restore::MISSING_EVERY)
        {
            Box::pin(self.upload_missing(service, true)).await?;
            self.missing_checked = Some(std::time::Instant::now());
        }
        if self.state.profile_recheck && unix_now() >= self.state.rewrite_due {
            self.state.profile_recheck = false;
            Box::pin(self.follow_profile(service)).await?;
        }
        if self.state.bootstrap || self.more_pages_to_pull() {
            self.progress.begin_downloading();
        }
        let (applied, waiting_for_key) =
            Box::pin(self.pull_until(service, wait_seconds, wake)).await?;
        captured += self.settle_rewrite_race()?;
        self.settle_moved_away()?;
        Box::pin(self.fetch_wanted(service)).await;
        Box::pin(self.rotate_domains(service, false)).await?;
        Box::pin(self.sign_checkpoint(service)).await?;
        for domain in self.loaded_domains() {
            self.swap_domain(domain);
            let result = Box::pin(self.sign_checkpoint(service)).await;
            self.swap_domain(domain);
            result?;
        }
        // A replacement the pull brought ends epochs whose records this
        // device writes again at once (§9); merges go out next round.
        if !stopped && !self.state.rewrite_epochs.is_empty() {
            captured += self.capture()?;
            if self.has_records_to_send() {
                let (files, bytes) = self.remaining_upload_work();
                self.progress.sync_uploads(files, bytes);
            }
            pushed += self.push_each(service, &mut waiting).await?;
        }
        if let Err(error) = self.receive_files(service).await {
            waiting.get_or_insert(error);
        }
        if pushed > 0 {
            self.usage_checked = None;
        }
        self.refresh_usage(service).await;
        if let Some(error) = waiting {
            self.save()?;
            return Err(error);
        }
        self.state.last_success = Some(unix_now());
        self.state.restore.gap = false;
        self.caught_up = true;
        if !self.is_syncing() && self.pending_count() == 0 {
            self.progress.reset();
        }
        self.save()?;
        Ok(Round {
            captured,
            pushed,
            applied: applied + self.take_applied(),
            waiting_for_key,
        })
    }

    /// Verifies the workspace on the server and takes its policy and keys,
    /// which must extend what the journal accepted (§8, §9), then compares
    /// this device's chain with the server's head (§14).
    pub async fn connect(&mut self, service: &mut SyncService) -> Result<(), SyncError> {
        // A device still bootstrapping takes the current epoch alone and
        // walks back only as far as something it reads needs (§18).
        let remote = if self.state.bootstrap {
            let mut remote = Box::pin(service.open_workspace_current(self.state.workspace)).await?;
            if let Some(accepted) = self.state.epochs.last() {
                Box::pin(service.older_epochs(&mut remote, accepted.body.epoch)).await?;
            }
            remote
        } else {
            Box::pin(service.open_workspace(self.state.workspace)).await?
        };
        self.adopt(remote)?;
        Box::pin(self.compare_own_chain(service)).await?;
        Box::pin(self.follow_profile(service)).await?;
        self.save()
    }

    /// Takes the workspace's latest profile, checked against the verified
    /// policy and the last one the device accepted (§25). When a change
    /// took the device that signed it out of the workspace, an owner or
    /// admin device signs the profile again at its accepted head; the
    /// server keeps the first.
    async fn follow_profile(&mut self, service: &mut SyncService) -> Result<(), SyncError> {
        // The profile lives in the workspace domain (§25).
        if self.remote.is_none() || self.active.is_some() {
            return Ok(());
        }
        let list = service.client().workspaces().await?;
        let Some(profile) = list
            .workspaces
            .0
            .into_iter()
            .find(|w| w.workspace == self.state.workspace)
            .and_then(|w| w.profile)
            .map(|p| p.0)
        else {
            return Ok(());
        };
        self.ensure_epoch(service, profile.body.epoch).await?;
        let Some(remote) = self.remote.as_ref() else {
            return Ok(());
        };
        let accepted = self.state.profile;
        if remote.epochs.ended_at(profile.body.epoch).is_some() {
            // A replacement skipped the epoch the profile was signed under:
            // the device that signed it signs it again under the current
            // epoch (§25); others keep the name they accepted.
            // After the random wait, so does each owner or admin device
            // that accepted that epoch and finds the profile still under it.
            let signer = profile.body.signer == self.credentials.keys.device();
            let accepted_it = self
                .state
                .ended_epochs
                .iter()
                .any(|e| e.body.epoch == profile.body.epoch);
            let due = unix_now() >= self.state.rewrite_due;
            if self.may_rename() && (signer || (accepted_it && due)) {
                let name = self.state.name.clone();
                return match self
                    .sign_profile(service, &name, profile.body.profile_revision)
                    .await
                {
                    // Another device's profile arrived first; the server
                    // keeps the first (§25).
                    Err(SyncError::Refused { code, .. }) if code == "profile_conflict" => Ok(()),
                    other => other,
                };
            }
            self.state.profile_recheck = accepted_it;
            return Ok(());
        }
        let signer_gone = !remote
            .policy
            .head_snapshot()
            .is_device(&profile.body.signer);
        if signer_gone {
            // A change took its signer out of the workspace, so the device
            // shows it no more; an owner or admin device signs the same
            // name again at its accepted head (§25).
            let name = check_profile_from(remote, &profile, accepted.as_ref(), false)?;
            if self.may_rename() {
                return self
                    .sign_profile(service, &name, profile.body.profile_revision)
                    .await;
            }
            return Ok(());
        }
        let name = check_profile(remote, &profile, accepted.as_ref())?;
        self.state.name = name;
        self.state.profile = Some(mark_of(&profile));
        Ok(())
    }

    /// Whether this device may change the profile: an owner or admin
    /// device in the accepted policy.
    fn may_rename(&self) -> bool {
        self.remote.as_ref().is_some_and(|r| {
            let snapshot = r.policy.head_snapshot();
            snapshot
                .account_of(&self.credentials.keys.device())
                .and_then(|account| snapshot.role(&account))
                .is_some_and(|role| matches!(role, Role::Owner | Role::Admin))
        })
    }

    /// Changes a member's role, removes a member, leaves, or transfers
    /// ownership (§8), as [`SyncService::change_member`], and takes the
    /// policy and keys that result. Returns the new policy revision.
    pub async fn change_member(
        &mut self,
        service: &mut SyncService,
        change: crate::sync::members::MemberChange,
    ) -> Result<u64, SyncError> {
        self.refuse_halted()?;
        if self.remote.is_none() {
            self.connect(service).await?;
        }
        let mut remote = self.remote.take().ok_or(SyncError::KeyMissing)?;
        let changed = service.change_member(&mut remote, change).await;
        self.adopt(remote)?;
        let revision = changed?;
        // The signer rotates each restricted domain it still reads (§9).
        self.sync_domains(service).await?;
        self.rotate_domains(service, true).await?;
        self.save()?;
        Ok(revision)
    }

    /// Test hook: push a new profile named `name`, as an owner or admin
    /// device of another client may (§25). Noura names a workspace after
    /// its folder and never renames one, but it takes a newer profile that
    /// another device pushed.
    #[cfg(feature = "test-hooks")]
    pub async fn push_profile_name(
        &mut self,
        service: &mut SyncService,
        name: &str,
    ) -> Result<(), SyncError> {
        self.refuse_halted()?;
        if self.remote.is_none() {
            self.connect(service).await?;
        }
        if !self.may_rename() {
            return Err(SyncError::Invalid(
                "Only the workspace's owner or an admin can rename it.".into(),
            ));
        }
        let latest = self.state.profile.map_or(0, |p| p.revision);
        self.sign_profile(service, name, latest).await?;
        self.save()
    }

    /// Signs and pushes a profile named `name` one above `latest`, under
    /// the latest epoch at the accepted policy head. When another device's
    /// profile took that revision first, the device takes that one.
    async fn sign_profile(
        &mut self,
        service: &mut SyncService,
        name: &str,
        latest: u64,
    ) -> Result<(), SyncError> {
        let epoch = self
            .state
            .epochs
            .last()
            .ok_or(SyncError::Check("sync_key_mismatch"))?;
        let key = self
            .keys
            .get(&epoch.body.epoch)
            .ok_or(SyncError::Check("sync_key_mismatch"))?;
        let (policy_revision, policy_head) = self
            .remote
            .as_ref()
            .ok_or(SyncError::Check("sync_workspace_unverified"))?
            .policy
            .head();
        let mut profile = Profile {
            workspace: self.state.workspace,
            profile_revision: latest + 1,
            epoch: epoch.body.epoch,
            policy_revision,
            policy_head,
            signer: self.credentials.keys.device(),
            nonce: Nonce::ZERO,
            ciphertext: Bytes(Vec::new()),
        };
        profile.seal_payload(
            &ProfilePayload {
                name: Text::new(name).map_err(|e| SyncError::Invalid(e.name().to_owned()))?,
            },
            key,
            &epoch.digest(),
            random(random_nonce())?,
        );
        let signed = Signed::sign(profile, self.credentials.keys.signing());
        match service
            .client()
            .push(
                self.state.workspace,
                vec![RecordRef::Profile(signed.clone())],
            )
            .await
        {
            Ok(_) => {
                self.state.name = name.to_owned();
                self.state.profile = Some(mark_of(&signed));
                Ok(())
            }
            Err(SyncError::Refused { code, .. }) if code == "profile_conflict" => {
                Box::pin(self.follow_profile(service)).await
            }
            Err(error) => Err(error),
        }
    }

    /// Takes a verified remote workspace's policy and keys, which must
    /// extend the journal's: the same change at each accepted revision and
    /// the accepted epochs, or a replacement that ended them.
    fn adopt(&mut self, remote: RemoteWorkspace) -> Result<(), SyncError> {
        let (revision, _) = remote.policy.head();
        if let Some(accepted) = self.state.policy.last() {
            let at = accepted.body.revision;
            if revision < at {
                return Err(SyncError::Check("sync_policy_rollback"));
            }
            if remote.policy.change(at).map(|c| c.digest()) != Some(accepted.digest()) {
                return Err(SyncError::Check("sync_policy_forked"));
            }
        }
        if let Some(accepted) = self.state.epochs.last() {
            let number = accepted.body.epoch;
            let kept = remote
                .epochs
                .get(number)
                .is_some_and(|e| e.digest == accepted.digest())
                || remote.epochs.ended_at(number).is_some();
            if !kept {
                return Err(SyncError::Check("sync_key_mismatch"));
            }
        }
        self.state.policy = policy_changes(&remote.policy);
        self.authors_dirty = true;
        let epochs: Vec<_> = remote.epochs_oldest_first().into_iter().cloned().collect();
        // Epochs this device accepted that a replacement ended: its own
        // records under them are written again (§9).
        let ended: Vec<_> = self
            .state
            .epochs
            .iter()
            .filter(|e| remote.epochs.ended_at(e.body.epoch).is_some())
            .cloned()
            .collect();
        for record in &ended {
            if !self
                .state
                .ended_epochs
                .iter()
                .any(|e| e.digest() == record.digest())
            {
                self.state.ended_epochs.push(record.clone());
                self.state.rewrite_epochs.push(record.body.epoch);
                // A rewrite already waiting keeps its deadline, so
                // replacements in quick succession can't keep pushing it
                // back (§9).
                let waiting = !self.state.rewrite_others.is_empty();
                self.state.rewrite_others.push(record.body.epoch);
                let due = unix_now()
                    + super::heads::random_wait(&(std::time::Duration::ZERO..self.rewrite_wait))
                        .as_secs();
                self.state.rewrite_due = if waiting {
                    self.state.rewrite_due.min(due)
                } else {
                    due
                };
            }
        }
        self.state.epochs = epochs;
        self.want_entries();
        if let Some(old) = self.state.envelope.take_if(|old| {
            ended.iter().any(|e| e.body.epoch == old.body.epoch) && remote.envelope.is_some()
        }) {
            self.state.ended_envelopes.push(old);
        }
        if remote.envelope.is_some() {
            self.state.envelope = remote.envelope.clone();
        }
        self.keys.extend(remote.keys.clone());
        self.state.restore.owner = remote
            .policy
            .head_snapshot()
            .members
            .get(&self.state.account)
            .is_some_and(|m| m.role == sync_protocol::records::Role::Owner);
        self.remote = Some(remote);
        Ok(())
    }

    /// Makes sure the device holds epoch `epoch`'s record and key, or
    /// knows that a replacement ended it, walking back through
    /// `epochs/{epoch}` from the oldest record it holds when it doesn't
    /// (§18, step 1).
    pub(super) async fn ensure_epoch(
        &mut self,
        service: &mut SyncService,
        epoch: u64,
    ) -> Result<(), SyncError> {
        let Some(remote) = self.remote.as_mut() else {
            return Ok(());
        };
        if remote.epochs.get(epoch).is_some() || remote.epochs.ended_at(epoch).is_some() {
            return Ok(());
        }
        service.older_epochs(remote, epoch).await?;
        self.keys.extend(remote.keys.clone());
        self.state.epochs = remote.epochs_oldest_first().into_iter().cloned().collect();
        self.save()
    }

    /// Takes the policy and keys again after a push response, a pull or a
    /// refusal named a revision above the accepted head (§9).
    async fn refresh(&mut self, service: &mut SyncService) -> Result<(), SyncError> {
        if service.client().restore_generation() > self.state.generation {
            return Err(SyncError::Check("sync_restore_generation"));
        }
        let mut remote = match self.remote.take() {
            Some(remote) => remote,
            None => service.open_workspace(self.state.workspace).await?,
        };
        let hint = self.entry_hint;
        let refreshed = async {
            service.refresh_policy(&mut remote).await?;
            service.refresh_keys_at(&mut remote, hint).await
        }
        .await;
        if let Err(error) = refreshed {
            self.remote = Some(remote);
            return Err(error);
        }
        let before = (self.accepted_revision(), self.state.ended_epochs.len());
        self.adopt(remote)?;
        if (self.accepted_revision(), self.state.ended_epochs.len()) != before {
            self.follow_profile(service).await?;
        }
        Ok(())
    }

    /// Whether a change gave back the access that ended sync, looking at
    /// the policy once per [`ACCESS_RECHECK`]. A failed look waits for the
    /// next one.
    async fn access_returned(&mut self, service: &mut SyncService) -> bool {
        let now = std::time::Instant::now();
        if self
            .access_checked
            .is_some_and(|at| now.duration_since(at) < ACCESS_RECHECK)
        {
            return false;
        }
        self.access_checked = Some(now);
        match self.check_access_again(service).await {
            Ok(returned) => returned,
            Err(error) => {
                tracing::debug!(kind = ?error.code(), "the policy didn't answer an ended sync");
                false
            }
        }
    }

    /// Looks at the policy now and resumes sync when it lets this device
    /// read the domain again, as after an invitation back: the same chain
    /// goes on (§8), and the next round pulls what it missed. Returns
    /// whether sync runs.
    pub async fn check_access_again(
        &mut self,
        service: &mut SyncService,
    ) -> Result<bool, SyncError> {
        if self.state.ended.is_none() {
            return Ok(true);
        }
        if self.remote.is_some() {
            self.refresh_policy(service).await?;
        } else {
            // After a restart: a removed device gets no key to open with.
            match service.open_workspace(self.state.workspace).await {
                Ok(remote) => self.remote = Some(remote),
                Err(SyncError::Refused { code, .. }) if code == "forbidden" => return Ok(false),
                Err(error) => return Err(error),
            }
        }
        if !self.can_read_domain() {
            return Ok(false);
        }
        self.state.ended = None;
        self.remote = None;
        self.caught_up = false;
        self.save()?;
        Ok(true)
    }

    fn can_read_domain(&self) -> bool {
        let own = self.credentials.keys.device();
        self.remote.as_ref().is_some_and(|remote| {
            remote
                .policy
                .head_snapshot()
                .can_read(&own, &self.state.domain)
        })
    }

    /// Takes the policy again, and nothing else: a device that lost its
    /// access may read the policy up to the change that took it (§7).
    async fn refresh_policy(&mut self, service: &mut SyncService) -> Result<(), SyncError> {
        if service.client().restore_generation() > self.state.generation {
            return Err(SyncError::Check("sync_restore_generation"));
        }
        let Some(mut remote) = self.remote.take() else {
            return Err(SyncError::KeyMissing);
        };
        let refreshed = service.refresh_policy(&mut remote).await;
        self.state.policy = policy_changes(&remote.policy);
        self.authors_dirty = true;
        self.remote = Some(remote);
        refreshed.map(|_| ())
    }

    /// The latest accepted change that took this device's read access to
    /// the domain, if the verified policy holds one at its head.
    fn access_ended(&self) -> Option<Ended> {
        let policy = &self.remote.as_ref()?.policy;
        let own = self.credentials.keys.device();
        let domain = self.state.domain;
        if policy.head_snapshot().can_read(&own, &domain) {
            return None;
        }
        let head = policy.head().0;
        (2..=head).rev().find_map(|revision| {
            let before = policy.at(revision - 1)?;
            let after = policy.at(revision)?;
            if !before.can_read(&own, &domain) || after.can_read(&own, &domain) {
                return None;
            }
            let change = policy.change(revision)?;
            let account = self.credentials.account;
            Some(Ended {
                revision,
                by_device: change.body.signer,
                by_account: before.account_of(&change.body.signer),
                account_removed: matches!(
                    change.body.kind,
                    PolicyKind::RemoveMember { account: removed } if removed == account
                ),
                domain_deleted: !after.domains.contains_key(&domain),
            })
        })
    }

    /// Compares the journal's head of this device's chain with the server's
    /// (§14): a server head above it means the server took records whose
    /// receipt never arrived, or the journal lost them. The device checks
    /// its own signature on each and goes on after them. A head below one
    /// the server acknowledged means the server went back.
    async fn compare_own_chain(&mut self, service: &mut SyncService) -> Result<(), SyncError> {
        let device = self.credentials.keys.device();
        let head = service
            .client()
            .chain_head(self.state.workspace, self.state.domain, device)
            .await?;
        let acked = self.state.own.acked.map_or(0, |(c, _, _)| c);
        let server = head.as_ref().map_or(0, |h| h.counter);
        if server < acked {
            return Err(SyncError::Check("sync_server_rollback"));
        }
        // 0.7.1 sealed a change the server had taken again at its own
        // position, where the server refuses it for good.
        let mut taken = Vec::new();
        let mut dropped = Vec::new();
        for counter in self.waiting_through(acked) {
            match self.own_record_at(service, counter).await {
                Err(SyncError::Refused { code, .. }) if code == "pruned" => dropped.push(counter),
                found => taken.extend(found?),
            }
        }
        if server == acked && self.waiting_through(acked).is_empty() {
            return Ok(());
        }
        // What the journal has no receipt for, oldest first.
        let mut last = self.state.own.acked;
        let mut next = acked + 1;
        // Whether the server dropped the record before `next`, which leaves
        // no digest to check the next one's `previous` against.
        let mut gap = false;
        while next <= server {
            let previous = last.map_or(Digest::ZERO, |(_, digest, _)| digest);
            let found = match self.own_record_at(service, next).await {
                Err(SyncError::Refused { code, .. }) if code == "pruned" => {
                    // The server took this position and dropped its record
                    // since a later one covers it (§19). The outbox's next
                    // record is the next that matters, then the head, whose
                    // place the server keeps.
                    dropped.push(next);
                    gap = true;
                    if next == server {
                        last = head.as_ref().map(|h| (h.counter, h.record_digest, h.seq));
                        break;
                    }
                    let waiting = self.state.outbox.iter().map(|o| o.record.body.counter);
                    next = waiting
                        .filter(|counter| *counter > next)
                        .min()
                        .map_or(server, |counter| counter.min(server));
                    continue;
                }
                found => found?,
            };
            let Some((op, seq)) = found else {
                return Err(SyncError::Check("sync_chain_gap"));
            };
            if !gap && op.body.previous != previous {
                return Err(SyncError::Check("sync_chain_forked"));
            }
            gap = false;
            next = op.body.counter + 1;
            last = Some((op.body.counter, op.digest(), seq));
            taken.push((op, seq));
        }
        for (op, seq) in taken {
            self.take_receipt(op, seq)?;
        }
        for counter in dropped {
            self.take_dropped(counter);
        }
        self.state.own.acked = last;
        let (counter, digest, _) = last.expect("the server holds a record");
        self.state.own.next = restore::rewound_next(self.state.own.next, counter);
        // The outbox's first record follows the server's head now.
        match self.state.outbox.first() {
            None => self.state.own.head = Some((counter, digest)),
            Some(first) if first.record.body.previous == digest => {}
            Some(_) => self.reseal_from(0, true)?,
        }
        Ok(())
    }

    /// Leaves the outbox as 0.7.1 did when the server had taken it before
    /// the app quit: sealed again at the positions the server counts.
    #[cfg(feature = "test-hooks")]
    pub fn seal_taken_again_for_testing(&mut self) {
        let last = &self.state.outbox.last().expect("a record").record;
        let taken = (last.body.counter, last.digest(), 0);
        self.reseal_from(0, true).expect("sealed");
        self.state.own.acked = Some(taken);
        self.save().expect("saved");
    }

    /// The counters at or below `acked` that records in the outbox hold.
    fn waiting_through(&self, acked: u64) -> Vec<u64> {
        let waiting = self.state.outbox.iter().map(|o| o.record.body.counter);
        waiting.filter(|counter| *counter <= acked).collect()
    }

    /// This device's record at `counter` as the server holds it, or its next
    /// one above when it skipped that counter, with its sequence.
    async fn own_record_at(
        &mut self,
        service: &mut SyncService,
        counter: u64,
    ) -> Result<Option<(Signed<Operation>, u64)>, SyncError> {
        let device = self.credentials.keys.device();
        let found = service
            .client()
            .chain_position(self.state.workspace, self.state.domain, device, counter)
            .await?;
        let Some(entry) = found else {
            return Ok(None);
        };
        let EntryRecord::Operation(op) = entry.record else {
            return Err(SyncError::Check("sync_chain_gap"));
        };
        let card = self.credentials.keys.card(self.credentials.account);
        if op.body.device != device || op.verify(&card.signing_public).is_err() {
            return Err(SyncError::Check("sync_chain_forked"));
        }
        Ok(Some((op, entry.seq)))
    }

    /// Takes the change in `op`, which the server holds at `seq`, out of the
    /// outbox: the record itself, or the one that seals it again.
    fn take_receipt(&mut self, op: Signed<Operation>, seq: u64) -> Result<(), SyncError> {
        let digest = op.digest();
        let Some(at) = self.state.outbox.iter().position(|o| {
            let waiting = &o.record;
            waiting.body.counter == op.body.counter
                && (waiting.digest() == digest || waiting.body.previous_attempt == digest)
        }) else {
            return Ok(());
        };
        let mut outgoing = self.state.outbox.remove(at);
        self.take_pair(&outgoing);
        let key = OpKey {
            device: op.body.device,
            counter: op.body.counter,
        };
        let object = self.state.objects.get_mut(&op.body.rid);
        if let Some(state) = object.and_then(|o| o.states.get_mut(&key)) {
            state.digest = digest;
            state.epoch = op.body.epoch;
        }
        let receipt = Receipt {
            record_digest: digest,
            domain: op.body.domain,
            seq,
        };
        outgoing.record = op;
        self.acknowledge(outgoing, &receipt)
    }

    /// The server takes a move's two records together (§9), so once it
    /// took `outgoing` the other one only waits for its own receipt.
    fn take_pair(&mut self, outgoing: &Outgoing) {
        let Some(pair) = outgoing.pair else {
            return;
        };
        let parked = self.state.restricted.values_mut();
        let outboxes = parked
            .map(|frame| &mut frame.outbox)
            .chain([&mut self.state.outbox]);
        for other in outboxes.flatten().filter(|o| o.pair == Some(pair)) {
            other.pair = None;
        }
        self.taken_pairs.push(pair);
    }

    /// Takes the change at `counter` out of the outbox: the server took it
    /// and dropped it since, as a later record covers it (§19). A file that
    /// still holds it is older than what the log brings.
    fn take_dropped(&mut self, counter: u64) {
        let mut waiting = self.state.outbox.iter();
        let Some(at) = waiting.position(|o| o.record.body.counter == counter) else {
            return;
        };
        let outgoing = self.state.outbox.remove(at);
        self.take_pair(&outgoing);
        let rid = outgoing.record.body.rid;
        self.state.waiting_for_space.remove(&rid);
        self.sending.sent.insert(rid);
        if let Some(blob) = &outgoing.upload {
            self.journal.forget(&state::upload_path(&blob.blob));
        }
        let key = OpKey {
            device: outgoing.record.body.device,
            counter,
        };
        if let Some(object) = self.state.objects.get_mut(&rid) {
            if object.base == Some(key) {
                if let Some(state) = object.states.get_mut(&key) {
                    state.seq = Some(0);
                }
            } else {
                object.states.remove(&key);
            }
        }
        self.recount_own(&rid);
    }

    /// Finds the local changes and signs each into the outbox, which
    /// reaches the disk before this returns. Works without a network.
    /// Returns how many changes it signed.
    pub fn capture(&mut self) -> Result<usize, SyncError> {
        self.authors_dirty = true;
        self.list_unread = false;
        // A held domain takes no new encryption; the files keep their
        // changes until the hold ends (§9).
        if self.stopped.is_some()
            || self.state.removal_hold
            || self.state.ended.is_some()
            || self.halted()
        {
            self.leave_unsignable_notes();
            return Ok(0);
        }
        self.refuse_missing_folder()?;
        self.merge_settings_copies();
        let rewritten = self.rewrite_skipped()?;
        let ticked = self.text_tick(std::time::Instant::now())?;
        let moved_markers = self.check_markers()?;
        // What changed while a command worked in the workspace itself, or
        // before a folder was restricted, only a walk finds.
        self.settle_what_chats_read()?;
        let loose = self.engine.loose();
        let unchecked = self.chats_unchecked();
        if !loose.is_empty() || unchecked {
            self.finding.walk_again();
        }
        // While the list of typed words doesn't read, every change that may
        // hold some waits for your answer, and sync stops until the list
        // reads again or nothing waits.
        let unread = self.engine.has_typed().err();
        if unread.is_some() {
            self.finding.walk_again();
        }
        let (mut listing, targeted) = self.local_listing()?;
        let typed = self.engine.has_typed().unwrap_or_default();
        let whole = listing.complete && !self.waits_for_files();
        let everything = (typed && !targeted && whole).then(|| listing.files.clone());
        if unchecked {
            self.check_chats(&listing)?;
        }
        self.learn_file_ids(&listing);
        let strays = self.strays(&listing);
        let before = self.before(&listing);
        let replaced = self.follow_files(&listing);
        self.waiting_now.clear();
        let missing = self.set_copies_aside(&mut listing)?;
        let held: BTreeSet<Id> = self.state.held.keys().copied().collect();
        let engine = self.engine.clone();
        let roots = self.state.held_roots.clone();
        let markers = self.marker_objects();
        let holding_new = self.markers_pending();
        // A file the journal doesn't map yet may be one a page or a
        // bootstrap wrote before a kill: the page comes back and maps it,
        // and until then it counts as no new object (§15, §18).
        let waiting_for_page = self.state.bootstrap || self.page_unfinished();
        let waiting: BTreeMap<String, Digest> = self
            .state
            .deleted_away
            .iter()
            .map(|f| (f.path.clone(), f.revision))
            .chain(self.arriving_paths())
            .collect();
        let (changes, mut skipped) = capture::changes(
            &listing,
            &self.state.objects,
            &markers,
            &held,
            &waiting,
            |path| {
                roots
                    .iter()
                    .any(|root| rebuild::beneath(path, &root.folder))
            },
            &self.state.crossing,
            &replaced,
            |rid, path| {
                if self.state.roots.is_empty() && self.state.objects[rid].domain.is_none() {
                    return false;
                }
                let to = domain_of(path, &self.state.roots);
                let from = self.state.objects[rid].domain;
                self.reaches_more(from, to)
            },
            |rid, path| {
                let to = domain_of(path, &self.state.roots);
                to.is_some() && self.reaches_more(to, self.state.objects[rid].domain)
            },
            |file| {
                let to = domain_of(&file.relative_path, &self.state.roots);
                let mut left = strays.for_file(file);
                left.any(|domain| self.reaches_more(Some(*domain), to))
            },
            |file| read_for_sync(&engine, &file.relative_path, file.size),
        );
        let look = self.settle_look(before, &listing, &skipped);
        for rid in missing {
            if let Some(gone) = look.gone(&rid) {
                self.waited_until_gone(&rid)?;
                self.forget_copy(&rid, gone);
            }
        }
        // A file you changed or took away leaves the list: a change uploads
        // as a new object (§18).
        let objects = &self.state.objects;
        self.state.deleted_away.retain(|f| {
            listing
                .files
                .iter()
                .any(|file| file.relative_path == f.path)
                && !objects
                    .values()
                    .any(|o| o.local.as_ref().is_some_and(|l| l.path == f.path))
        });
        let mut signed = rewritten + ticked + moved_markers;
        self.reviews.clear();
        self.ask_while_unread(&look);
        let mut waits: BTreeSet<Id> = BTreeSet::new();
        for change in &changes {
            if let Change::Update { rid, found } = change
                && let Some(from) = self.object_domain(rid)
                && self.reaches_more(
                    Some(from),
                    domain_of(&found.file.relative_path, &self.state.roots),
                )
            {
                self.waits_now(*rid, found, &[from]);
            }
        }
        self.keep_loose_skips(&loose, &skipped)?;
        for change in changes {
            // The mark of what a command changed comes first: this look is the
            // last one that can tell.
            if let Change::Create(found)
            | Change::Update { found, .. }
            | Change::Ask { found, .. } = &change
            {
                self.keep_loose(&loose, found)?;
                if let Some(left) = self.left_here(&found.file.relative_path) {
                    skipped.push(left);
                    continue;
                }
            }
            // A note between the halves of its move takes the edit along (§9).
            if let Change::Touch { rid, .. } | Change::Update { rid, .. } = &change
                && self.state.deferred_moves.contains_key(rid)
            {
                continue;
            }
            if let Change::Touch { rid, found } | Change::Update { rid, found } = &change {
                let own = self.state.objects[rid].local.as_ref();
                if look.hides(rid, own.map(|l| l.path.as_str()), &found.file.relative_path) {
                    continue;
                }
            }
            match change {
                Change::Touch { rid, found } => {
                    if let Some(object) = self.state.objects.get_mut(&rid) {
                        object.local = Some(found.local());
                    }
                }
                Change::Create(found) => {
                    if waiting_for_page {
                        skipped.push(Skipped {
                            path: found.file.relative_path.clone(),
                            why: SkipWhy::WaitsForPage,
                        });
                        continue;
                    }
                    if !self.may_write(domain_of(&found.file.relative_path, &self.state.roots)) {
                        skipped.push(Skipped {
                            path: found.file.relative_path.clone(),
                            why: SkipWhy::CantWrite,
                        });
                        continue;
                    }
                    if found.file.size > sync_protocol::blob::MAX_BLOB_FILE {
                        skipped.push(Skipped {
                            path: found.file.relative_path.clone(),
                            why: SkipWhy::TooLarge,
                        });
                        continue;
                    }
                    if self.above_plan(found.file.size) {
                        skipped.push(Skipped {
                            path: found.file.relative_path.clone(),
                            why: SkipWhy::AbovePlan,
                        });
                        continue;
                    }
                    // Until the device applied every marker it reads, it
                    // can't tell where a new file goes (§9).
                    if holding_new {
                        skipped.push(Skipped {
                            path: found.file.relative_path.clone(),
                            why: SkipWhy::HeldRoot,
                        });
                        continue;
                    }
                    let domain = domain_of(&found.file.relative_path, &self.state.roots);
                    let Some(cleared) = self.clear(None, &found, domain)? else {
                        continue;
                    };
                    let rid = random(Id::random())?;
                    self.state.objects.insert(
                        rid,
                        Object {
                            object_id: found.object_id.clone(),
                            domain,
                            ..Object::default()
                        },
                    );
                    self.in_domain(domain, |sync| sync.sign_file(rid, cleared, Vec::new()))?;
                    signed += 1;
                }
                Change::Ask {
                    rid: Some(rid),
                    found,
                } => self.hold_mapped(rid, &found)?,
                Change::Ask { rid: None, found } => {
                    if waiting_for_page {
                        skipped.push(Skipped {
                            path: found.file.relative_path.clone(),
                            why: SkipWhy::WaitsForPage,
                        });
                        continue;
                    }
                    let domain = domain_of(&found.file.relative_path, &self.state.roots);
                    self.hold_unmapped(&found, domain)?;
                }
                Change::Update { rid, found } => {
                    // A file that waits outside its domain is known by where
                    // it sits, whatever keeps it waiting (§9).
                    let source = self.object_domain(&rid);
                    let to = domain_of(&found.file.relative_path, &self.state.roots);
                    if self.reaches_more(source, to) {
                        self.waited_until_replaced(&rid, &found)?;
                        self.state.crossing.insert(rid, found.local());
                        waits.insert(rid);
                    }
                    if found.file.size > sync_protocol::blob::MAX_BLOB_FILE {
                        skipped.push(Skipped {
                            path: found.file.relative_path.clone(),
                            why: SkipWhy::TooLarge,
                        });
                        continue;
                    }
                    if self.above_plan(found.file.size) {
                        skipped.push(Skipped {
                            path: found.file.relative_path.clone(),
                            why: SkipWhy::AbovePlan,
                        });
                        continue;
                    }
                    let domain = self.object_domain(&rid);
                    if !self.may_write(domain) {
                        if self.holds_base(&rid, &found) {
                            self.state.objects.get_mut(&rid).expect("listed").local =
                                Some(found.local());
                        } else {
                            skipped.push(Skipped {
                                path: found.file.relative_path.clone(),
                                why: SkipWhy::CantWrite,
                            });
                        }
                        continue;
                    }
                    // A file that crossed a root is a move between domains,
                    // and a workspace-domain object inside a new root waits
                    // for its move (§9).
                    let target = domain_of(&found.file.relative_path, &self.state.roots);
                    if target != domain {
                        // A note that moves to another domain leaves text
                        // mode as a `file` operation (§22).
                        let moved = self.crossing(rid, &found, domain, target)?;
                        signed += moved;
                        if moved > 0 {
                            waits.remove(&rid);
                            self.end_text(rid)?;
                        }
                        continue;
                    }
                    if self.left_before_its_move(&rid) {
                        skipped.push(self.skip_crossing(&found.file.relative_path));
                        continue;
                    }
                    let Some(cleared) = self.clear(Some(rid), &found, domain)? else {
                        continue;
                    };
                    if self.in_text_mode(&rid) {
                        signed += self.capture_text(rid, cleared, false)?;
                        continue;
                    }
                    if self.uncovered(&rid) {
                        self.hold_uncovered_file(rid, &found);
                        continue;
                    }
                    self.in_domain(domain, |sync| {
                        let covers = sync.edit_covers(&rid);
                        sync.sign_file(rid, cleared, covers)
                    })?;
                    signed += 1;
                }
                Change::Delete { rid } => {
                    let Some(gone) = look.gone(&rid) else {
                        continue;
                    };
                    self.waited_until_gone(&rid)?;
                    let domain = self.object_domain(&rid);
                    if !self.may_write(domain) {
                        if let Some(local) = &self.state.objects[&rid].local {
                            skipped.push(Skipped {
                                path: local.path.clone(),
                                why: SkipWhy::CantWrite,
                            });
                        }
                        continue;
                    }
                    if self.uncovered(&rid) {
                        self.hold_uncovered_delete(rid);
                        continue;
                    }
                    self.in_domain(domain, |sync| {
                        let covers = sync.delete_covers(&rid);
                        sync.sign_delete(rid, covers, gone)
                    })?;
                    self.state.gone_at.remove(&rid);
                    self.end_text(rid)?;
                    signed += 1;
                }
            }
        }
        signed += self.delete_again(&mut skipped)?;
        // An object this device wrote that yields its path to another
        // object moves to the name it shows (§16).
        for rid in self.yielded_moves() {
            let Some(local) = self.state.objects[&rid].local.clone() else {
                continue;
            };
            let Ok(found) = self.found_on_disk(&local.path) else {
                continue;
            };
            let domain = self.object_domain(&rid);
            let Some(cleared) = self.clear(Some(rid), &found, domain)? else {
                continue;
            };
            // A text-mode note moves by a text update that writes `path`
            // (§22).
            if self.in_text_mode(&rid) {
                signed += self.capture_text(rid, cleared, true)?;
                continue;
            }
            if !self.may_write(domain) || self.uncovered(&rid) {
                continue;
            }
            self.in_domain(domain, |sync| {
                let covers = sync.edit_covers(&rid);
                sync.sign_file(rid, cleared, covers)
            })?;
            signed += 1;
        }
        signed += self.finish_moves()?;
        skipped.append(&mut self.skipped_now);
        skipped.sort();
        // A listing from the journal holds only known files, so what the
        // last walk left out still stands.
        if targeted {
            let still = |line: &&Skipped| {
                line.why != SkipWhy::StaysHere || self.left_here(&line.path).is_some()
            };
            skipped.extend(self.skipped.iter().filter(still).cloned());
            skipped.sort();
            skipped.dedup();
        }
        self.skipped = skipped;
        // A change that still waits for space went back into an outbox; one
        // you undid or deleted waits for nothing.
        let signed_rids: BTreeSet<Id> = self
            .state
            .outbox
            .iter()
            .chain(self.state.restricted.values().flat_map(|f| &f.outbox))
            .map(|o| o.record.body.rid)
            .collect();
        self.state
            .waiting_for_space
            .retain(|rid| signed_rids.contains(rid));
        self.state
            .crossing
            .retain(|rid, _| waits.contains(rid) || look.gone(rid).is_none());
        self.settle_returned();
        self.save()?;
        if let Some(files) = everything {
            // Everyone in the workspace has such bytes, whatever waits.
            let synced = |revision: &str| {
                Digest::from_hex(revision).is_some_and(|revision| self.synced_for(&revision, None))
            };
            self.engine.settle_typed(&files, synced).map_err(core)?;
        }
        // Every file that such a command changed has its mark now.
        for (run, _) in loose.iter().filter(|(_, loose)| loose.ended) {
            self.engine.forget_loose(run);
        }
        if let Some(error) = unread
            && !waiting_for_page
        {
            self.end_unread_list(error, whole)?;
        }
        Ok(signed)
    }

    /// Starts a new list of typed words in place of the one that doesn't
    /// read, for which `error` stopped sync, once you answered for every
    /// file that waits only because of it. What waits for another reason
    /// goes on waiting, and the new list says it may hold such words too. A
    /// look that wasn't `complete` can't tell.
    fn end_unread_list(
        &mut self,
        error: local_core::CoreError,
        complete: bool,
    ) -> Result<(), SyncError> {
        let asks = self.reviews.iter().any(|review| review.shown.only_unread())
            || self.state.held.values().any(|held| held.unread);
        self.list_unread = true;
        if asks {
            return Err(core(error));
        }
        if !complete {
            return Err(SyncError::Invalid("Noura can't read this folder.".into()));
        }
        // What this look couldn't tell waits once another one can.
        let skipped = self.skipped.iter();
        let skipped = skipped.filter(|line| line.why != SkipWhy::StaysHere);
        let skipped = skipped.map(|line| &line.path);
        let held = self.state.held.values().map(|held| &held.path);
        let outside = self.state.crossing.values().map(|local| &local.path);
        let moves = self.reviews.iter().map(|review| &review.path);
        let waiting = held.chain(outside).chain(moves);
        let notes = skipped.chain(waiting).filter(|path| {
            let path = path.to_ascii_lowercase();
            path.ends_with(".md")
        });
        let notes: BTreeSet<String> = notes.cloned().collect();
        let notes: Vec<String> = notes.into_iter().collect();
        self.engine.replace_unread_list(&notes).map_err(core)?;
        self.list_unread = false;
        Ok(())
    }

    /// Whether the policy this device accepted lets it write `domain`.
    /// Before it connected it can't tell, and the server has the last word.
    fn may_write(&self, domain: Option<Id>) -> bool {
        let device = self.credentials.keys.device();
        self.remote.as_ref().is_none_or(|remote| {
            let domain = domain.unwrap_or(remote.domain);
            remote.policy.head_snapshot().can_write(&device, &domain)
        })
    }

    /// Whether `found` holds the state the object's file started from, so
    /// a device that can't write has nothing to keep.
    fn holds_base(&self, rid: &Id, found: &Found) -> bool {
        self.state.objects.get(rid).is_some_and(|object| {
            object
                .base
                .and_then(|base| object.states.get(&base))
                .and_then(|state| state.content.as_ref())
                .is_some_and(|content| {
                    content.revision == found.revision && content.path == found.file.relative_path
                })
        })
    }

    /// Whether an edit of `rid` could name no cover though the log holds
    /// live operations on it. A state with no cover would count as a patch
    /// that nobody can read (§13), and any cover the device could name now
    /// would replace a version it never read (§14), so it signs nothing.
    pub(super) fn uncovered(&self, rid: &Id) -> bool {
        !self.live_ops(rid).is_empty() && self.edit_covers(rid).is_empty()
    }

    /// Holds `found`, an edit with no cover to name, for your choice (§15).
    pub(super) fn hold_uncovered_file(&mut self, rid: Id, found: &Found) {
        if let Some(object) = self.state.objects.get_mut(&rid) {
            object.local = Some(found.local());
        }
        self.hold_file(rid, found.local());
    }

    /// Holds a delete with no cover to name for your choice (§15). The
    /// version you hold is the file's absence.
    fn hold_uncovered_delete(&mut self, rid: Id) {
        let Some(local) = self
            .state
            .objects
            .get_mut(&rid)
            .and_then(|o| o.local.take())
        else {
            return;
        };
        self.state.held.insert(
            rid,
            Held {
                path: local.path,
                revision: Digest::ZERO,
                copy: false,
                unread: false,
            },
        );
    }

    /// The covers of a delete of `rid`: a note's whole lineage, since its
    /// patches go with it, and an edit's covers for any other object. When
    /// its file waited before it counted as deleted, they are the ones from
    /// before the wait, so what others wrote meanwhile meets the delete as
    /// an edit (§15).
    pub(super) fn delete_covers(&self, rid: &Id) -> Vec<Cover> {
        if let Some(covers) = self.state.gone_at.get(rid).filter(|c| !c.is_empty()) {
            let had = covers.iter().map(|cover| OpKey {
                device: cover.device,
                counter: cover.counter,
            });
            return self.covers_of(rid, &had.collect());
        }
        let text = self.in_text_mode(rid)
            || self.state.objects.get(rid).is_some_and(|object| {
                object
                    .base
                    .and_then(|base| object.states.get(&base))
                    .and_then(|state| state.content.as_ref())
                    .is_some_and(|content| content.text.is_some())
            });
        if text {
            let view = self.live_ops(rid).into_iter().collect();
            self.covers_of(rid, &view)
        } else {
            self.edit_covers(rid)
        }
    }

    /// Signs again each delete the server refused. Returns how many records
    /// it signed.
    fn delete_again(&mut self, skipped: &mut Vec<Skipped>) -> Result<usize, SyncError> {
        let rids: Vec<Id> = self
            .state
            .objects
            .iter()
            .filter(|(rid, object)| object.delete_again && !self.state.held.contains_key(rid))
            .map(|(rid, _)| *rid)
            .collect();
        let mut signed = 0;
        for rid in rids {
            let domain = self.object_domain(&rid);
            if !self.may_write(domain) {
                if let Some(path) = self.synced_path_of(&rid) {
                    skipped.push(Skipped {
                        path,
                        why: SkipWhy::CantWrite,
                    });
                }
                continue;
            }
            self.in_domain(domain, |sync| {
                let covers = sync.delete_covers(&rid);
                sync.sign_delete(rid, covers, Gone::by_sync())
            })?;
            signed += 1;
        }
        Ok(signed)
    }

    /// The covers of an edit to `rid` (§13, §16): the state the local file
    /// holds and every live state identical to it, and this device's own
    /// earlier records, so the other branches of a conflict stay live.
    fn edit_covers(&self, rid: &Id) -> Vec<Cover> {
        let Some(object) = self.state.objects.get(rid) else {
            return Vec::new();
        };
        let mut view: BTreeSet<OpKey> = BTreeSet::new();
        if object.cover_all {
            view.extend(self.live_states(rid));
        }
        if let Some(base) = object.base {
            view.insert(base);
            let base_content = object.states.get(&base).and_then(|s| s.content.clone());
            if let Some(base_content) = base_content {
                for key in self.live_states(rid) {
                    let same = object
                        .states
                        .get(&key)
                        .and_then(|s| s.content.as_ref())
                        .is_some_and(|c| same_state(c, &base_content));
                    if same {
                        view.insert(key);
                    }
                }
            }
        }
        self.covers_of(rid, &view)
    }

    /// Covers naming each device's highest operation in `view`, and this
    /// device's highest record on `rid`, so it leaves none of its own
    /// earlier states live.
    fn covers_of(&self, rid: &Id, view: &BTreeSet<OpKey>) -> Vec<Cover> {
        let own = self.credentials.keys.device();
        let mut highest: BTreeMap<Id, u64> = BTreeMap::new();
        for key in view {
            let entry = highest.entry(key.device).or_default();
            *entry = (*entry).max(key.counter);
        }
        if let Some(object) = self.state.objects.get(rid)
            && object.own_highest > 0
        {
            let entry = highest.entry(own).or_default();
            *entry = (*entry).max(object.own_highest);
        }
        let mut covers: Vec<Cover> = highest
            .into_iter()
            .map(|(device, counter)| Cover { device, counter })
            .collect();
        covers.sort_by_key(|c| c.device);
        covers.truncate(sync_protocol::records::MAX_COVERS);
        covers
    }

    /// The live state operations on `rid`, in log order.
    fn live_states(&self, rid: &Id) -> Vec<OpKey> {
        let domain = self.state.objects.get(rid).and_then(|o| o.domain);
        self.log_of(domain)
            .live
            .live(rid)
            .into_iter()
            .filter(|(_, class)| *class == OpClass::State)
            .map(|(op, _)| OpKey {
                device: op.device,
                counter: op.counter,
            })
            .collect()
    }

    fn sign_file(
        &mut self,
        rid: Id,
        cleared: Cleared,
        covers: Vec<Cover>,
    ) -> Result<(), SyncError> {
        self.sign_file_from(rid, cleared, covers, None)
    }

    /// [`Self::sign_file`], with the `origin` of a move between domains.
    fn sign_file_from(
        &mut self,
        rid: Id,
        cleared: Cleared,
        covers: Vec<Cover>,
        origin: Option<sync_protocol::records::Origin>,
    ) -> Result<(), SyncError> {
        cleared.check(self.active)?;
        let found = cleared.found();
        self.settle_file_id(found.file.file_id);
        // A file relocated under `<root> (shared)` keeps its synced path
        // (§9).
        let existing = self
            .state
            .objects
            .get(&rid)
            .is_some_and(|o| o.base.is_some());
        let synced = if existing {
            synced_path(&found.file.relative_path, &self.state.roots)
        } else {
            found.file.relative_path.clone()
        };
        let path = self.sync_path(&synced)?;
        let size = found
            .bytes
            .as_ref()
            .map_or(found.file.size, |bytes| bytes.len() as u64);
        let (content, blob, upload) =
            if capture::fits_inline(&found.file.relative_path, &found.object_id, size) {
                let bytes = match &found.bytes {
                    Some(bytes) => bytes.clone(),
                    None => self
                        .engine
                        .read_synced(&found.file.relative_path)
                        .map_err(core)?
                        .filter(|bytes| hash(bytes) == found.revision)
                        .ok_or(SyncError::FileChanged)?,
                };
                (
                    Content::Inline {
                        bytes: Bytes(bytes),
                    },
                    None,
                    None,
                )
            } else {
                let (blob, upload) = self.blob_for(rid, found)?;
                let kept = KeptBlob::wrap(&blob, &self.blob_wrap);
                (Content::Blob(blob), kept, upload)
            };
        let base_bytes = if settle::is_mergeable_object_id(&found.object_id) && size <= 256 * 1024 {
            match &content {
                Content::Inline { bytes } => Some(bytes.0.clone()),
                _ => found.bytes.clone(),
            }
        } else {
            None
        };
        let payload = Payload {
            rid,
            kind: PayloadKind::File {
                object_id: Text::new(found.object_id.clone())
                    .map_err(|e| SyncError::Invalid(e.name().to_owned()))?,
                path,
                revision: found.revision,
                content,
                origin,
            },
        };
        let carried = Carried {
            path: synced,
            revision: found.revision,
            delete: false,
            object_id: found.object_id.clone(),
            kept: None,
            blob,
            text: None,
            moved: None,
            told: false,
        };
        let payload = Sealable::file(payload, &cleared);
        let key = self.sign(rid, false, covers, &payload, carried)?;
        if let Some(bytes) = base_bytes {
            self.keep_managed_base(&rid, &key, &settle::Body::Bytes(bytes));
        }
        if let Some(outgoing) = self.state.outbox.last_mut() {
            outgoing.upload = upload;
        }
        let object = self.state.objects.get_mut(&rid).expect("signed for it");
        object.local = Some(found.local());
        object.object_id = found.object_id.clone();
        object.base = Some(key);
        object.cover_all = false;
        object.author = Some(self.credentials.account);
        self.authors_dirty = true;
        Ok(())
    }

    /// Encrypts the file at `path` again into `blob_ref`'s pending upload,
    /// only when it still holds `revision`, since a blob key never seals
    /// other bytes (§21). Returns whether the upload holds the blob's
    /// ciphertext now.
    pub(super) fn seal_again(
        &self,
        path: &str,
        revision: &Digest,
        blob_ref: &sync_protocol::records::BlobRef,
    ) -> Result<bool, SyncError> {
        let unreadable =
            |e: std::io::Error| super::local_failure("Noura can't read a file it was syncing.", e);
        let Some(mut file) = self.engine.open_synced(path).map_err(core)? else {
            return Ok(false);
        };
        let mut hasher = blake3::Hasher::new();
        hasher.update_reader(&mut file).map_err(unreadable)?;
        if Digest(*hasher.finalize().as_bytes()) != *revision {
            return Ok(false);
        }
        std::io::Seek::rewind(&mut file).map_err(unreadable)?;
        let len = file.metadata().map_err(unreadable)?.len();
        #[cfg(feature = "test-hooks")]
        self.sealed_again
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let upload = state::upload_path(&blob_ref.blob);
        let key = blob_ref.blob_key.clone();
        let rebuilt = self.journal.keep_with(&upload, |out| {
            sync_protocol::blob::encrypt_blob_to(
                std::io::BufReader::with_capacity(1 << 16, file),
                len,
                blob_ref.blob,
                key,
                out,
            )
            .map_err(|e| SyncError::Invalid(e.to_string()))
        });
        let same = matches!(&rebuilt, Ok((rebuilt, _))
            if rebuilt.ciphertext_digest == blob_ref.ciphertext_digest);
        if !same {
            self.journal.forget(&upload);
        }
        Ok(same)
    }

    /// The blob for `found`'s bytes (§21). A state of the object that
    /// already carries those bytes in a blob lends its `blob_ref`, so a move
    /// inside the domain uploads nothing. Otherwise the bytes go into a new
    /// blob under a fresh key, encrypted as they stream from the file, or
    /// from memory when the walk read them, into the journal, which keeps
    /// the ciphertext until the upload completes; the second value is that
    /// pending upload. A file whose bytes no longer hash to `found`'s
    /// revision fails, and the next round captures it again.
    fn blob_for(
        &self,
        rid: Id,
        found: &Found,
    ) -> Result<(sync_protocol::records::BlobRef, Option<BlobMeta>), SyncError> {
        let revision = found.revision;
        if let Some(blob_ref) = &self.lent_blob
            && self.seal_again(&found.file.relative_path, &revision, blob_ref)?
        {
            return Ok((blob_ref.clone(), Some(BlobMeta::of(blob_ref))));
        }
        if let Some(object) = self.state.objects.get(&rid)
            && let Some(blob) = object
                .states
                .values()
                .filter_map(|state| state.content.as_ref())
                .filter(|content| content.revision == revision)
                .find_map(|content| content.blob.as_ref()?.open(&self.blob_wrap))
        {
            return Ok((blob, None));
        }
        let blob = random(Id::random())?;
        let key = random(SecretKey::random())?;
        let encrypt = |out: &mut dyn std::io::Write| -> Result<_, SyncError> {
            let result = match &found.bytes {
                Some(bytes) => sync_protocol::blob::encrypt_blob_to(
                    &bytes[..],
                    bytes.len() as u64,
                    blob,
                    key,
                    out,
                ),
                None => {
                    let file = self
                        .engine
                        .open_synced(&found.file.relative_path)
                        .map_err(core)?
                        .ok_or_else(|| SyncError::Invalid("the file went away".into()))?;
                    let len = file
                        .metadata()
                        .map_err(|e| {
                            super::local_failure("Noura can't read a file it was syncing.", e)
                        })?
                        .len();
                    sync_protocol::blob::encrypt_blob_to(
                        std::io::BufReader::with_capacity(1 << 16, file),
                        len,
                        blob,
                        key,
                        out,
                    )
                }
            };
            let (blob_ref, file_hash) = result.map_err(|e| SyncError::Invalid(e.to_string()))?;
            if file_hash != revision {
                return Err(SyncError::Invalid(
                    "the file changed while sync read it".into(),
                ));
            }
            Ok(blob_ref)
        };
        let upload = state::upload_path(&blob);
        let blob_ref = match self.journal.keep_with(&upload, encrypt) {
            Ok(blob_ref) => blob_ref,
            Err(error) => {
                self.journal.forget(&upload);
                return Err(error);
            }
        };
        let meta = BlobMeta::of(&blob_ref);
        Ok((blob_ref, Some(meta)))
    }

    /// Uploads each blob of the outbox's records that hasn't reached the
    /// server yet (§21), up to [`CONCURRENT_BLOBS`] concurrently. The
    /// ciphertext stays in the journal until the server acknowledges the
    /// record that lists it. With an upload turn set, attachments stop once
    /// it passed or an interrupt is raised, and the ones still on their way
    /// go behind the records that can go out now.
    async fn upload_blobs(&mut self, service: &mut SyncService) -> Result<(), SyncError> {
        use futures::stream::{FuturesUnordered, StreamExt};

        struct Done {
            index: usize,
            blob: Id,
            result: Result<(bool, u64), SyncError>,
        }

        let until = self
            .upload_turn
            .map(|turn| std::time::Instant::now() + turn);
        let mut sent = false;
        let checked = self.plan_checked;
        let mut dirty = false;
        let mut last_save = std::time::Instant::now();
        let mut cursor = 0usize;

        loop {
            let mut in_flight: FuturesUnordered<
                std::pin::Pin<Box<dyn std::future::Future<Output = Done> + Send>>,
            > = FuturesUnordered::new();
            let mut active_indices = BTreeSet::new();
            let mut active_blobs = BTreeSet::new();
            let mut deferred_same_blob = false;
            let mut needs_missing_file_prep = false;
            let mut errors: Vec<(usize, Id, SyncError)> = Vec::new();
            let (progress_tx, mut progress_rx) =
                tokio::sync::mpsc::unbounded_channel::<(Id, u64, u64)>();

            let drain_progress =
                |progress: &mut progress::ProgressTracker,
                 rx: &mut tokio::sync::mpsc::UnboundedReceiver<(Id, u64, u64)>| {
                    while let Ok((blob_id, offset, bytes)) = rx.try_recv() {
                        if bytes == 0 {
                            progress.note_upload_resumed(blob_id, offset);
                        } else {
                            progress.note_upload_blob_sent(blob_id, offset, bytes);
                        }
                    }
                };

            loop {
                while errors.is_empty()
                    && !needs_missing_file_prep
                    && in_flight.len() < CONCURRENT_BLOBS
                    && cursor < self.state.outbox.len()
                {
                    let index = cursor;
                    let may_wait = self.may_wait(index);
                    let over = self.typing_only
                        || (sent
                            && (until.is_some_and(|u| std::time::Instant::now() >= u)
                                || self.transfer_interrupted()));
                    let Some(blob) = self.state.outbox[index]
                        .upload
                        .as_ref()
                        .filter(|_| !self.state.outbox[index].uploaded)
                        .cloned()
                    else {
                        cursor += 1;
                        continue;
                    };
                    if over && may_wait {
                        cursor += 1;
                        continue;
                    }
                    if active_indices.contains(&index) {
                        cursor += 1;
                        continue;
                    }
                    if active_blobs.contains(&blob.blob) {
                        deferred_same_blob = true;
                        cursor += 1;
                        continue;
                    }
                    let upload = state::upload_path(&blob.blob);
                    let path = self.journal.dir().join(&upload);
                    if !path.exists() {
                        if !in_flight.is_empty() {
                            needs_missing_file_prep = true;
                            break;
                        }
                        if !self.seal_listed(index, &blob)? {
                            self.created_blobs.remove(&blob.blob);
                            self.give_up_blob(index)?;
                            self.save()?;
                            dirty = false;
                            last_save = std::time::Instant::now();
                            continue;
                        }
                    }

                    sent = true;
                    self.sending.owed = false;
                    active_indices.insert(index);
                    active_blobs.insert(blob.blob);
                    cursor += 1;

                    let mut client = service.client().clone();
                    let workspace = self.state.workspace;
                    let domain = self.state.domain;
                    let known_offset = self.created_blobs.get(&blob.blob).copied();
                    let worker_until = until.filter(|_| may_wait);
                    let worker_interrupt =
                        may_wait.then(|| self.transfer_interrupt.clone()).flatten();
                    let tx = progress_tx.clone();
                    let blob_id = blob.blob;

                    in_flight.push(Box::pin(async move {
                        let result = client
                            .upload_blob_progress(
                                workspace,
                                domain,
                                &blob,
                                &path,
                                known_offset,
                                worker_until,
                                worker_interrupt.as_deref(),
                                |offset, bytes| {
                                    let _ = tx.send((blob_id, offset, bytes));
                                },
                            )
                            .await;
                        Done {
                            index,
                            blob: blob_id,
                            result,
                        }
                    }));
                }

                if in_flight.is_empty() {
                    drain_progress(&mut self.progress, &mut progress_rx);
                    break;
                }

                tokio::select! {
                    biased;
                    Some(done) = in_flight.next() => {
                        drain_progress(&mut self.progress, &mut progress_rx);
                        active_indices.remove(&done.index);
                        active_blobs.remove(&done.blob);
                        match done.result {
                            Ok((complete, offset)) => {
                                if complete {
                                    self.created_blobs.remove(&done.blob);
                                    for outgoing in &mut self.state.outbox {
                                        if outgoing
                                            .upload
                                            .as_ref()
                                            .is_some_and(|u| u.blob == done.blob)
                                        {
                                            outgoing.uploaded = true;
                                        }
                                    }
                                    dirty = true;
                                    if last_save.elapsed() >= UPLOAD_SAVE_EVERY
                                        && errors.is_empty()
                                    {
                                        self.save()?;
                                        dirty = false;
                                        last_save = std::time::Instant::now();
                                    }
                                } else {
                                    self.created_blobs.insert(done.blob, offset);
                                }
                            }
                            Err(error) => {
                                self.created_blobs.remove(&done.blob);
                                errors.push((done.index, done.blob, error));
                            }
                        }
                    }
                    Some((blob_id, offset, bytes)) = progress_rx.recv() => {
                        if bytes == 0 {
                            self.progress.note_upload_resumed(blob_id, offset);
                        } else {
                            self.progress.note_upload_blob_sent(blob_id, offset, bytes);
                        }
                    }
                }
            }

            if !errors.is_empty() {
                errors.sort_by_key(|(index, _, _)| *index);
                for (_, blob_id, error) in errors {
                    let Some(pos) = self.state.outbox.iter().position(|o| {
                        !o.uploaded && o.upload.as_ref().is_some_and(|u| u.blob == blob_id)
                    }) else {
                        continue;
                    };
                    match error {
                        // One of the records behind it may be the delete that frees
                        // the space (§20).
                        SyncError::Refused { code, .. } if code == "quota_exceeded" => {
                            self.wait_for_space(pos)?;
                            dirty = true;
                        }
                        // The workspace takes nothing until it's back within its
                        // owner's plan; the record waits where it is (§20).
                        SyncError::Refused { code, .. } if code == "over_plan" => {
                            self.over_plan_now();
                            self.save()?;
                            return Ok(());
                        }
                        // The file stays on this device, and captures leave it out
                        // while it stays above the plan's largest file (§20).
                        SyncError::Refused { code, detail, .. } if code == "file_too_large" => {
                            self.state.max_file = detail
                                .as_deref()
                                .and_then(|d| FileTooLargeDetail::from_bytes(d).ok())
                                .map(|d| d.max_file_bytes)
                                .or(self.state.max_file);
                            self.max_file_learned = Some(std::time::Instant::now());
                            self.give_up_blob(pos)?;
                            dirty = true;
                        }
                        SyncError::Refused { code, .. } if code == "forbidden" => {
                            if let Err(error) =
                                Box::pin(self.refused_at(service, pos, &code, None)).await
                            {
                                if dirty {
                                    self.save()?;
                                }
                                return Err(error);
                            }
                            dirty = true;
                        }
                        error => {
                            if error.waited_out() {
                                service.client().forget_connections();
                            }
                            if dirty {
                                self.save()?;
                            }
                            return Err(error);
                        }
                    }
                }
                if dirty {
                    self.save()?;
                    dirty = false;
                    last_save = std::time::Instant::now();
                }
                if self.plan_checked != checked {
                    return Ok(());
                }
                cursor = 0;
                continue;
            }

            if needs_missing_file_prep {
                continue;
            }

            let over = self.typing_only
                || (sent
                    && (until.is_some_and(|u| std::time::Instant::now() >= u)
                        || self.transfer_interrupted()));
            if deferred_same_blob && !over {
                cursor = 0;
                continue;
            }
            break;
        }

        if dirty {
            self.save()?;
        }
        if self.attachments_wait() {
            self.uploads_left = true;
            self.let_others_pass()?;
        }
        Ok(())
    }

    /// Sets how long one round uploads attachments before it lets other
    /// changes through, instead of until they're all up.
    pub fn set_upload_turn(&mut self, turn: std::time::Duration) {
        self.upload_turn = Some(turn);
    }

    /// Sets an interrupt flag that makes in-flight attachment uploads and
    /// downloads yield at the next segment boundary.
    pub fn set_transfer_interrupt(&mut self, interrupt: Option<Arc<AtomicBool>>) {
        self.transfer_interrupt = interrupt;
    }

    /// Whether interactive work asked an in-flight attachment transfer to
    /// yield.
    pub(super) fn transfer_interrupted(&self) -> bool {
        self.transfer_interrupt
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::Relaxed))
    }

    /// Whether the last round left an attachment on its way up, so the
    /// next one has more to send.
    pub fn uploading(&self) -> bool {
        self.uploads_left
    }

    /// Whether the outbox's record at `index` lists an attachment that
    /// isn't up yet and that other records needn't wait for. A text-mode
    /// note's blob holds typing, and a half of a move goes with the other.
    fn may_wait(&self, index: usize) -> bool {
        let outgoing = &self.state.outbox[index];
        let body = &outgoing.record.body;
        let key = OpKey {
            device: body.device,
            counter: body.counter,
        };
        outgoing.upload.is_some()
            && !outgoing.uploaded
            && !outgoing.rewrite
            && outgoing.pair.is_none()
            && self
                .state
                .objects
                .get(&body.rid)
                .and_then(|object| object.states.get(&key)?.content.as_ref())
                .is_some_and(|content| content.text.is_none())
    }

    /// Signs the attachments that are still on their way up again behind
    /// the records that can go out now. A push lists a record only once its
    /// blob is up, so the server has none of these records, nor any behind
    /// them; the counters they held stay skipped (§14).
    fn let_others_pass(&mut self) -> Result<(), SyncError> {
        let ready = |index: usize| !self.may_wait(index);
        let Some(last) = (0..self.state.outbox.len()).rev().find(|i| ready(*i)) else {
            return Ok(());
        };
        let mut moved = Vec::new();
        for index in 0..last {
            let rid = self.state.outbox[index].record.body.rid;
            // A later change of the same file covers this one.
            let followed = self.state.outbox[index + 1..]
                .iter()
                .any(|later| later.record.body.rid == rid);
            if self.may_wait(index) && !followed {
                moved.push(index);
            }
        }
        let Some(first) = moved.first().copied() else {
            return Ok(());
        };
        let mut waiting = Vec::new();
        for index in &moved {
            waiting.push(self.open_outgoing(&self.state.outbox[*index].record)?);
        }
        let waiting: Vec<_> = moved
            .into_iter()
            .zip(waiting)
            .rev()
            .map(|(index, payload)| (self.state.outbox.remove(index), payload))
            .collect();
        self.reseal_from(first, true)?;
        for (outgoing, payload) in waiting.into_iter().rev() {
            let body = &outgoing.record.body;
            let old = OpKey {
                device: body.device,
                counter: body.counter,
            };
            let object = self.state.objects.get_mut(&body.rid);
            let state = object.and_then(|object| object.states.remove(&old));
            let content = state
                .and_then(|state| state.content)
                .ok_or_else(|| SyncError::Invalid("an attachment lost its state".into()))?;
            let covers = body.supersedes.to_vec();
            let payload = Sealable::again(payload);
            let new = self.sign(body.rid, body.delete, covers, &payload, content)?;
            let object = self.state.objects.get_mut(&body.rid).expect("signed");
            if object.base == Some(old) {
                object.base = Some(new);
            }
            let signed = self.state.outbox.last_mut().expect("signed");
            signed.upload = outgoing.upload;
            signed.reseals = outgoing.reseals;
        }
        self.save()
    }

    /// Uploads the blob of the outbox's record at `index`. A refused upload
    /// goes the way of a refused record, so the records behind it still go
    /// out (§20). Returns whether the record stayed at `index`.
    async fn upload_at(
        &mut self,
        service: &mut SyncService,
        index: usize,
        until: Option<std::time::Instant>,
    ) -> Result<bool, SyncError> {
        let until = until.filter(|_| self.may_wait(index));
        let blob = self.state.outbox[index]
            .upload
            .clone()
            .expect("the record has a blob to upload");
        let upload = state::upload_path(&blob.blob);
        let path = self.journal.dir().join(&upload);
        if !path.exists() && !self.seal_listed(index, &blob)? {
            self.give_up_blob(index)?;
            self.save()?;
            return Ok(false);
        }
        let workspace = self.state.workspace;
        let domain = self.state.domain;
        let blob_id = blob.blob;
        self.created_blobs.remove(&blob_id);
        let progress = &mut self.progress;
        let uploaded = service
            .client()
            .upload_blob_progress(
                workspace,
                domain,
                &blob,
                &path,
                None,
                until,
                None,
                |offset, sent| {
                    if sent == 0 {
                        progress.note_upload_resumed(blob_id, offset);
                    } else {
                        progress.note_upload_blob_sent(blob_id, offset, sent);
                    }
                },
            )
            .await;
        let stayed = match uploaded {
            Ok((complete, _)) => {
                self.state.outbox[index].uploaded = complete;
                true
            }
            // One of the records behind it may be the delete that frees
            // the space (§20).
            Err(SyncError::Refused { code, .. }) if code == "quota_exceeded" => {
                self.wait_for_space(index)?;
                false
            }
            // The workspace takes nothing until it's back within its
            // owner's plan; the record waits where it is (§20).
            Err(SyncError::Refused { code, .. }) if code == "over_plan" => {
                self.over_plan_now();
                true
            }
            // The file stays on this device, and captures leave it out
            // while it stays above the plan's largest file (§20).
            Err(SyncError::Refused { code, detail, .. }) if code == "file_too_large" => {
                self.state.max_file = detail
                    .as_deref()
                    .and_then(|d| FileTooLargeDetail::from_bytes(d).ok())
                    .map(|d| d.max_file_bytes)
                    .or(self.state.max_file);
                self.max_file_learned = Some(std::time::Instant::now());
                self.give_up_blob(index)?;
                false
            }
            Err(SyncError::Refused { code, .. }) if code == "forbidden" => {
                Box::pin(self.refused_at(service, index, &code, None)).await?;
                false
            }
            Err(error) => return Err(error),
        };
        self.save()?;
        Ok(stayed)
    }

    /// Writes the blob of the outbox's record at `index` to the journal
    /// again, from the file, when the file still holds the record's bytes.
    fn seal_listed(&self, index: usize, blob: &BlobMeta) -> Result<bool, SyncError> {
        let record = &self.state.outbox[index].record;
        let key = OpKey {
            device: record.body.device,
            counter: record.body.counter,
        };
        let Some(object) = self.state.objects.get(&record.body.rid) else {
            return Ok(false);
        };
        let Some(content) = object.states.get(&key).and_then(|s| s.content.as_ref()) else {
            return Ok(false);
        };
        let opened = self
            .blob_of_record(record, blob)
            .or_else(|| content.blob.as_ref()?.open(&self.blob_wrap));
        let Some(blob_ref) = opened else {
            return Ok(false);
        };
        let path = object.local.as_ref().map_or(&content.path, |l| &l.path);
        self.seal_again(path, &content.revision, &blob_ref)
    }

    /// The whole `blob_ref` of `blob`, from the encrypted payload of a
    /// record this device signed: the key stays there and nowhere else in
    /// the outbox (§15).
    fn blob_of_record(
        &self,
        record: &Signed<Operation>,
        blob: &BlobMeta,
    ) -> Option<sync_protocol::records::BlobRef> {
        let payload = self.open_outgoing(record).ok()?;
        let (PayloadKind::File {
            content: Content::Blob(blob_ref),
            ..
        }
        | PayloadKind::TextSnapshot {
            content: Content::Blob(blob_ref),
            ..
        }
        | PayloadKind::TextUpdate {
            content: Content::Blob(blob_ref),
            ..
        }) = payload.kind
        else {
            return None;
        };
        (blob_ref.blob == blob.blob).then_some(blob_ref)
    }

    /// Opens a record of this device's outbox.
    fn open_outgoing(&self, record: &Signed<Operation>) -> Result<Payload, SyncError> {
        let key = self
            .keys
            .get(&record.body.epoch)
            .ok_or(SyncError::Check("sync_key_mismatch"))?;
        let epoch_record = self
            .state
            .epochs
            .iter()
            .chain(self.state.ended_epochs.iter())
            .find(|e| e.body.epoch == record.body.epoch)
            .map(|e| e.digest())
            .ok_or(SyncError::Check("sync_key_mismatch"))?;
        // A record that covers nothing may be a new object's state or a
        // text update, and only its payload tells which.
        record
            .body
            .open_payload(key, &epoch_record, OpClass::State)
            .or_else(|_| record.body.open_payload(key, &epoch_record, OpClass::Patch))
            .map_err(|_| SyncError::Check("sync_record_unreadable"))
    }

    /// Takes out the record at `index`, whose blob no longer exists anywhere
    /// and whose file moved on: the file keeps the change, and the next
    /// capture signs it again (§14).
    pub(super) fn give_up_blob(&mut self, index: usize) -> Result<(), SyncError> {
        let rejected = self.give_up(index)?;
        self.reseal_replacing_or_end(index, &rejected)
    }

    /// [`Self::give_up_blob`], which leaves sealing the later records again
    /// to its caller.
    pub(super) fn give_up(&mut self, index: usize) -> Result<Signed<Operation>, SyncError> {
        let rejected = self.take_outgoing(index).record;
        self.hold_refused_snapshot(&rejected)?;
        self.keep_local(&rejected, false);
        self.resend_text_later(&rejected);
        Ok(rejected)
    }

    /// The server finds the blob of the outbox's record at `index`
    /// incomplete (§14): the upload's offset tells whether it lost the blob.
    /// A complete upload contradicts the refusal, so the same bytes go out
    /// later, and otherwise the blob goes up again.
    async fn blob_incomplete(
        &mut self,
        service: &mut SyncService,
        index: usize,
        refused: SyncError,
    ) -> Result<(), SyncError> {
        let Some(blob) = self.listed_blob(index) else {
            return Err(refused);
        };
        let offset = match service
            .client()
            .blob_offset(&self.state.workspace, &blob.blob)
            .await
        {
            Err(SyncError::Refused { code, .. }) if code == "not_found" => 0,
            offset => offset?,
        };
        if offset >= blob.ciphertext_length {
            return Err(refused);
        }
        let outgoing = &mut self.state.outbox[index];
        outgoing.upload = Some(blob);
        outgoing.uploaded = false;
        self.upload_at(service, index, None).await.map(|_| ())
    }

    /// The blob the outbox's record at `index` lists: one it brought, or
    /// one it borrowed from an earlier state.
    fn listed_blob(&self, index: usize) -> Option<BlobMeta> {
        let outgoing = &self.state.outbox[index];
        let record = &outgoing.record;
        let key = OpKey {
            device: record.body.device,
            counter: record.body.counter,
        };
        outgoing.upload.clone().or_else(|| {
            self.state
                .objects
                .get(&record.body.rid)?
                .states
                .get(&key)?
                .content
                .as_ref()?
                .blob
                .as_ref()
                .map(|blob| blob.meta.clone())
        })
    }

    fn sign_delete(&mut self, rid: Id, covers: Vec<Cover>, _: Gone) -> Result<(), SyncError> {
        self.sign_removal(rid, covers, DeleteReason::Deleted, None)
    }

    /// Signs a delete of `rid`: an ordinary one, or the source half of a
    /// move, which names the `target`.
    fn sign_removal(
        &mut self,
        rid: Id,
        covers: Vec<Cover>,
        reason: DeleteReason,
        target: Option<sync_protocol::records::Origin>,
    ) -> Result<(), SyncError> {
        let object = &self.state.objects[&rid];
        let started = object
            .base
            .and_then(|base| object.states.get(&base))
            .and_then(|state| state.content.as_ref())
            .map_or(Digest::ZERO, |content| content.revision);
        let revision = object.local.as_ref().map_or(started, |l| l.revision);
        let moved = target.as_ref().map(|target| target.rid);
        let payload = Payload {
            rid,
            kind: PayloadKind::Delete {
                object_id: Text::new(object.object_id.clone())
                    .map_err(|e| SyncError::Invalid(e.name().to_owned()))?,
                revision,
                reason,
                target,
            },
        };
        let carried = Carried {
            path: String::new(),
            revision,
            delete: true,
            object_id: object.object_id.clone(),
            kept: None,
            blob: None,
            text: None,
            moved,
            told: true,
        };
        #[cfg(feature = "test-hooks")]
        let carried = as_recorded(carried, self.leaves_copies);
        let payload = Sealable::delete(payload)?;
        let key = self.sign(rid, true, covers, &payload, carried)?;
        let object = self.state.objects.get_mut(&rid).expect("signed for it");
        object.local = None;
        object.base = Some(key);
        object.delete_again = false;
        object.author = Some(self.credentials.account);
        self.authors_dirty = true;
        Ok(())
    }

    /// Seals `payload` under the latest epoch and signs it into this
    /// device's chain at its next counter, raising the reservation first
    /// when the counter lies past it, and appends it to the outbox.
    fn sign(
        &mut self,
        rid: Id,
        delete: bool,
        covers: Vec<Cover>,
        payload: &Sealable,
        carried: Carried,
    ) -> Result<OpKey, SyncError> {
        let counter = self.state.own.next;
        let device = self.credentials.keys.device();
        if self.mark.needs_block(&self.state.domain, counter) {
            self.mark.reserve(&self.state.domain, counter);
            self.mark
                .write(&*self.secrets, &device, &self.state.workspace)?;
        }
        let previous = self.state.own.head.map_or(Digest::ZERO, |(_, d)| d);
        let signed = self.seal(
            counter,
            previous,
            Digest::ZERO,
            rid,
            delete,
            covers.clone(),
            payload,
        )?;
        self.state.own.next = counter + 1;
        self.state.own.head = Some((counter, signed.digest()));
        let key = OpKey { device, counter };
        let epoch = signed.body.epoch;
        let policy_revision = signed.body.policy_revision;
        let object = self.state.objects.entry(rid).or_default();
        object.own_highest = counter;
        object.states.insert(
            key,
            StateInfo {
                digest: signed.digest(),
                seq: None,
                covers,
                content: Some(carried),
                epoch,
                policy_revision,
            },
        );
        self.state.outbox.push(Outgoing {
            record: signed,
            reseals: 0,
            rewrite: false,
            upload: None,
            uploaded: false,
            pair: None,
        });
        Ok(key)
    }

    /// Seals and signs an operation at `counter` under the latest epoch and
    /// the accepted policy head.
    #[allow(clippy::too_many_arguments)]
    fn seal(
        &self,
        counter: u64,
        previous: Digest,
        previous_attempt: Digest,
        rid: Id,
        delete: bool,
        covers: Vec<Cover>,
        payload: &Sealable,
    ) -> Result<Signed<Operation>, SyncError> {
        let payload = payload.payload();
        let epoch = self
            .state
            .epochs
            .last()
            .ok_or(SyncError::Check("sync_key_mismatch"))?;
        let key = self
            .keys
            .get(&epoch.body.epoch)
            .ok_or(SyncError::Check("sync_key_mismatch"))?;
        let head = self
            .state
            .policy
            .last()
            .ok_or(SyncError::Check("sync_workspace_unverified"))?;
        // The latest checkpoint this device reached (§13).
        let (checkpoint_seq, checkpoint) = self.state.log.checkpoints.named();
        let mut op = Operation {
            workspace: self.state.workspace,
            domain: self.state.domain,
            device: self.credentials.keys.device(),
            counter,
            previous,
            epoch: epoch.body.epoch,
            policy_revision: head.body.revision,
            policy_head: head.digest(),
            previous_attempt,
            generation: self.state.generation,
            checkpoint_seq,
            checkpoint,
            rid,
            delete,
            supersedes: Sorted::new(covers).map_err(|e| SyncError::Invalid(e.name().to_owned()))?,
            blobs: Sorted::new(listed_blobs(payload))
                .map_err(|e| SyncError::Invalid(e.name().to_owned()))?,
            nonce: Nonce::ZERO,
            ciphertext: Bytes(Vec::new()),
        };
        op.seal_payload(payload, key, &epoch.digest(), random(random_nonce())?)
            .map_err(|e| SyncError::Invalid(e.to_string()))?;
        Ok(Signed::sign(op, self.credentials.keys.signing()))
    }

    /// Re-seals the outbox's records from `index` on at their own
    /// positions, under the latest epoch and policy head, each naming the
    /// attempt it replaces in `previous_attempt`; the later records' links
    /// change with it (§14). A re-seal that a newer epoch or policy change
    /// doesn't force counts toward the cap of 3 at its position. A record
    /// whose position the server gave to another one takes a new position.
    fn reseal_from(&mut self, index: usize, forced: bool) -> Result<(), SyncError> {
        self.reseal(index, forced, None)
    }

    /// [`Self::reseal_from`], with `replacing` putting the first record at
    /// the position a rejected record held, naming that record (§14).
    fn reseal(
        &mut self,
        index: usize,
        forced: bool,
        replacing: Option<(u64, Digest)>,
    ) -> Result<(), SyncError> {
        self.reseal_covering(index, forced, replacing, None)
    }

    /// [`Self::reseal`], with `covers` taking the place of the first
    /// record's.
    fn reseal_covering(
        &mut self,
        index: usize,
        forced: bool,
        replacing: Option<(u64, Digest)>,
        covers: Option<Vec<Cover>>,
    ) -> Result<(), SyncError> {
        let own = self.credentials.keys.device();
        let mut previous = if index == 0 {
            self.state.own.acked.map_or(Digest::ZERO, |(_, d, _)| d)
        } else {
            self.state.outbox[index - 1].record.digest()
        };
        let mut below = if index == 0 {
            self.state.own.acked.map_or(0, |(c, _, _)| c)
        } else {
            self.state.outbox[index - 1].record.body.counter
        };
        // The new counter of each record that takes another position, by its
        // old one: the later records of its object cover it there.
        let mut renumbered: BTreeMap<u64, u64> = BTreeMap::new();
        for i in index..self.state.outbox.len() {
            let old = self.state.outbox[i].record.clone();
            let payload = Sealable::again(self.open_outgoing(&old)?);
            if i == index && !forced {
                self.state.outbox[i].reseals += 1;
                if self.state.outbox[i].reseals > RESEAL_LIMIT {
                    self.stopped = Some("sync_reseal_limit");
                    return Err(SyncError::Check("sync_reseal_limit"));
                }
            }
            let (counter, attempt) = match replacing {
                Some((counter, rejected)) if i == index => (counter, rejected),
                _ if old.body.counter > below => (old.body.counter, old.digest()),
                // Another record of this device holds the position.
                _ => {
                    let next = self.state.own.next.max(below + 1);
                    if self.mark.needs_block(&self.state.domain, next) {
                        self.mark.reserve(&self.state.domain, next);
                        self.mark
                            .write(&*self.secrets, &own, &self.state.workspace)?;
                    }
                    self.state.own.next = next + 1;
                    (next, Digest::ZERO)
                }
            };
            below = counter;
            let follow = |covers: &mut [Cover]| {
                for cover in covers.iter_mut().filter(|cover| cover.device == own) {
                    if let Some(now) = renumbered.get(&cover.counter) {
                        cover.counter = *now;
                    }
                }
            };
            let mut supersedes = match &covers {
                Some(covers) if i == index => covers.clone(),
                _ => old.body.supersedes.to_vec(),
            };
            follow(&mut supersedes);
            let resealed = self.seal(
                counter,
                previous,
                attempt,
                old.body.rid,
                old.body.delete,
                supersedes,
                &payload,
            )?;
            previous = resealed.digest();
            let old_key = OpKey {
                device: own,
                counter: old.body.counter,
            };
            let new_key = OpKey {
                device: own,
                counter,
            };
            if let Some(object) = self.state.objects.get_mut(&old.body.rid) {
                if let Some(mut state) = object.states.remove(&old_key) {
                    state.digest = resealed.digest();
                    state.epoch = resealed.body.epoch;
                    follow(&mut state.covers);
                    object.states.insert(new_key, state);
                }
                if object.base == Some(old_key) {
                    object.base = Some(new_key);
                }
            }
            self.rekey_text(&old.body.rid, old_key, new_key)?;
            if counter != old.body.counter {
                renumbered.insert(old.body.counter, counter);
            }
            self.state.outbox[i].record = resealed;
            self.recount_own(&old.body.rid);
        }
        if let Some(last) = self.state.outbox.last() {
            self.state.own.head = Some((last.record.body.counter, last.record.digest()));
        }
        Ok(())
    }

    /// Sets `rid`'s highest own counter from the states the journal keeps,
    /// after records of this device left or moved.
    fn recount_own(&mut self, rid: &Id) {
        let own = self.credentials.keys.device();
        if let Some(object) = self.state.objects.get_mut(rid) {
            object.own_highest = object
                .states
                .keys()
                .filter(|k| k.device == own)
                .map(|k| k.counter)
                .max()
                .unwrap_or(0);
        }
    }

    /// Pushes every domain's outbox, with each move between domains in one
    /// push. Returns how many records the server acknowledged, or the first
    /// refusal that left a record waiting, once every domain had its turn.
    pub async fn push_everything(&mut self, service: &mut SyncService) -> Result<usize, SyncError> {
        let mut waiting = None;
        let pushed = Box::pin(self.push_each(service, &mut waiting)).await?;
        waiting.map_or(Ok(pushed), Err)
    }

    /// [`Self::push_everything`], which leaves the first refusal that kept
    /// a record waiting in `waiting`: one domain's refusal stops no other
    /// domain, and no pull.
    async fn push_each(
        &mut self,
        service: &mut SyncService,
        waiting: &mut Option<SyncError>,
    ) -> Result<usize, SyncError> {
        let mut pushed = 0;
        self.sending.owed = false;
        self.uploads_left = false;
        self.pushes_left = false;
        self.sending.waits = 0;
        self.sign_taken_back()?;
        let mut looks = 0;
        loop {
            self.sending.cut = false;
            if self.must_look()? {
                Box::pin(self.look_before_sending(service)).await?;
                looks += 1;
                // The rest goes next round.
                if !self.looked_lately() || looks > MAX_LOOKS {
                    self.pushes_left = self.has_records_to_send();
                    return Ok(pushed);
                }
            }
            let result = Box::pin(self.push_here(service)).await;
            pushed += keep_waiting(result, waiting)?;
            for domain in self.loaded_domains() {
                self.swap_domain(domain);
                let result = Box::pin(self.push_here(service)).await;
                self.swap_domain(domain);
                pushed += keep_waiting(result, waiting)?;
            }
            // A pair that lost a half at its upload holds its domain's
            // outbox until it comes undone (§9).
            let undone = self.undo_lone_pairs()?;
            let result = Box::pin(self.push_pairs(service)).await;
            let moved = keep_waiting(result, waiting)?;
            pushed += moved;
            if moved == 0 && undone == 0 && !self.sending.cut {
                return Ok(pushed);
            }
        }
    }

    /// Pushes the workspace domain's outbox alone, after a fetch.
    pub async fn push(&mut self, service: &mut SyncService) -> Result<usize, SyncError> {
        self.sending.owed = false;
        if self.must_look()? {
            self.look_before_sending(service).await?;
        }
        self.push_here(service).await
    }

    /// Whether the workspace is over plan and it isn't time to try yet.
    fn over_plan_waits(&self) -> bool {
        self.state.over_plan
            && self
                .plan_checked
                .is_some_and(|at| at.elapsed() < ACCESS_RECHECK)
    }

    /// Pushes the active domain's outbox in order, one push at a time, each
    /// at most 1 MiB, until it's empty or the server refuses a record that
    /// waits (§15). The same bytes go out on every retry. Returns how many
    /// records the server acknowledged.
    async fn push_here(&mut self, service: &mut SyncService) -> Result<usize, SyncError> {
        if service.client().restore_generation() > self.state.generation {
            return Err(SyncError::Check("sync_restore_generation"));
        }
        if self.halted() {
            return Ok(0);
        }
        if self.state.removal_hold {
            return Ok(0);
        }
        // Over plan, the device tries one push a minute, and its changes
        // wait in the outbox meanwhile (§20).
        if self.over_plan_waits() {
            return Ok(0);
        }
        if self.state.over_plan {
            self.plan_checked = Some(std::time::Instant::now());
        }
        // Records sealed under an epoch that a rotation since replaced go
        // out re-sealed under the current one (§9).
        let latest = self.state.epochs.last().map_or(0, |e| e.body.epoch);
        if let Some(index) = self
            .state
            .outbox
            .iter()
            .position(|o| o.record.body.epoch != latest)
        {
            self.reseal_from(index, true)?;
            self.save()?;
        }
        let checked = self.plan_checked;
        let mut acknowledged = 0;
        if self.attachments_wait() {
            // What can go out now doesn't wait for the attachments' turn.
            self.let_others_pass()?;
            acknowledged += Box::pin(self.send_outbox(service)).await?;
        }
        Box::pin(self.upload_blobs(service)).await?;
        if self.plan_checked != checked {
            return Ok(acknowledged);
        }
        Ok(acknowledged + Box::pin(self.send_outbox(service)).await?)
    }

    /// Whether attachments wait for a turn of their own.
    fn attachments_wait(&self) -> bool {
        self.upload_turn.is_some() && (0..self.state.outbox.len()).any(|index| self.may_wait(index))
    }

    /// Pushes the records whose blobs are up, in order. Returns how many
    /// the server acknowledged.
    async fn send_outbox(&mut self, service: &mut SyncService) -> Result<usize, SyncError> {
        let mut acknowledged = 0;
        let mut attempts = 0;
        if self.stopped.is_none() {
            self.take_back_uploads()?;
        }
        // A move's records leave in one push across domains (§9).
        while self.state.outbox.first().is_some_and(|o| o.pair.is_none()) {
            // At the re-seal cap the device signs nothing more there, but
            // retries the last attempt's bytes (§14).
            let at_cap = self.stopped == Some("sync_reseal_limit");
            if self.stopped.is_some() && !at_cap {
                return Ok(acknowledged);
            }
            if self.state.over_plan && attempts > 0 {
                return Ok(acknowledged);
            }
            // Someone may have restricted a folder meanwhile (§9).
            if !self.may_send()? {
                return Ok(acknowledged);
            }
            attempts += 1;
            if attempts > 64 {
                // The rest goes next round, after the pull.
                self.pushes_left = true;
                return Ok(acknowledged);
            }
            let mut size = 0;
            let mut batch = Vec::new();
            for outgoing in &self.state.outbox {
                let record = RecordRef::Operation(outgoing.record.clone());
                let len = record.to_bytes().len();
                if outgoing.pair.is_some()
                    || (self.upload_turn.is_some()
                        && outgoing.upload.is_some()
                        && !outgoing.uploaded)
                    || (!batch.is_empty() && size + len > MAX_BODY - PUSH_MARGIN)
                {
                    break;
                }
                size += len;
                batch.push(record);
            }
            let sent = batch.len();
            // What's left lists attachments that are still on their way up.
            if sent == 0 {
                return Ok(acknowledged);
            }
            let workspace = self.state.workspace;
            match service.client().push_once(workspace, batch).await {
                Ok(Pushed::Wait(wait)) => {
                    self.wait_to_send(wait).await?;
                    return Ok(acknowledged);
                }
                Ok(Pushed::Taken(response)) => {
                    self.state.over_plan = false;
                    let outgoing: Vec<Outgoing> = self.state.outbox.drain(..sent).collect();
                    let record_bytes: u64 = outgoing
                        .iter()
                        .map(|o| o.record.body.ciphertext.0.len() as u64)
                        .sum();
                    for (outgoing, receipt) in outgoing.into_iter().zip(response.receipts.0.iter())
                    {
                        self.acknowledge(outgoing, receipt)?;
                    }
                    let (rem_files, rem_bytes) = self.remaining_upload_work();
                    self.progress.note_upload_records_sent(
                        sent,
                        record_bytes,
                        size as u64,
                        rem_files,
                        rem_bytes,
                    );
                    acknowledged += sent;
                    attempts = 0;
                    if at_cap {
                        self.stopped = None;
                    }
                    self.save()?;
                    let accepted = self.state.policy.last().map_or(0, |c| c.body.revision);
                    if response.policy_revision > accepted {
                        self.refresh(service).await?;
                    }
                }
                Err(SyncError::Refused { .. }) if at_cap => {
                    return Err(SyncError::Check("sync_reseal_limit"));
                }
                Err(SyncError::Refused { code, detail, .. }) => {
                    let handled = self.refused(service, &code, detail.as_deref()).await;
                    self.save()?;
                    handled?;
                }
                Err(error) => {
                    self.sending.unanswered = true;
                    self.look_again();
                    return Err(error);
                }
            }
        }
        Ok(acknowledged)
    }

    /// Records the server's receipt for a record that left the outbox.
    fn acknowledge(&mut self, outgoing: Outgoing, receipt: &Receipt) -> Result<(), SyncError> {
        let record = &outgoing.record;
        if receipt.record_digest != record.digest() {
            return Err(SyncError::Network(
                "the push returned another record's receipt".into(),
            ));
        }
        self.state.own.acked = Some((record.body.counter, record.digest(), receipt.seq));
        self.state.waiting_for_space.remove(&record.body.rid);
        self.sending.sent.insert(record.body.rid);
        if let Some(blob) = &outgoing.upload {
            self.journal.forget(&state::upload_path(&blob.blob));
        }
        let key = OpKey {
            device: record.body.device,
            counter: record.body.counter,
        };
        if let Some(state) = self
            .state
            .objects
            .get_mut(&record.body.rid)
            .and_then(|o| o.states.get_mut(&key))
        {
            state.seq = Some(receipt.seq);
        }
        Ok(())
    }

    /// Handles a refused push (§14): checks the reason against what the
    /// device can verify, then re-seals, replaces, drops or keeps the
    /// failing record. Returns an error when the record waits.
    async fn refused(
        &mut self,
        service: &mut SyncService,
        code: &str,
        detail: Option<&[u8]>,
    ) -> Result<(), SyncError> {
        let failure = detail.and_then(|d| PushFailureDetail::from_bytes(d).ok());
        let (index, record_code, record_detail) = match &failure {
            Some(f) => (
                f.record_index as usize,
                f.code.0.as_str(),
                f.record_detail.as_ref().map(|d| d.0.clone()),
            ),
            None => (0, code, None),
        };
        self.refused_at(service, index, record_code, record_detail)
            .await
    }

    /// [`Self::refused`], for the record at `index` of the outbox.
    async fn refused_at(
        &mut self,
        service: &mut SyncService,
        index: usize,
        record_code: &str,
        record_detail: Option<Vec<u8>>,
    ) -> Result<(), SyncError> {
        let code = record_code;
        if index >= self.state.outbox.len() {
            return Err(SyncError::Refused {
                code: code.to_owned(),
                status: 0,
                detail: None,
            });
        }
        let refused = || SyncError::Refused {
            code: record_code.to_owned(),
            status: 409,
            detail: None,
        };
        match record_code {
            "epoch_stale" | "rotation_pending" => {
                let before = self.accepted_epoch();
                let revision = self.accepted_revision();
                // An envelope that waits for its epoch's entry holds up no
                // rotation: the device took the policy, and it rotates from
                // the key it accepted.
                match self.refresh(service).await {
                    Err(SyncError::KeyMissing)
                        if self
                            .remote
                            .as_ref()
                            .is_some_and(|remote| service.rotation_pending(remote)) => {}
                    refreshed => refreshed?,
                }
                if let Some(remote) = self.remote.as_mut()
                    && service.rotation_pending(remote)
                {
                    service.rotate_if_pending(remote).await?;
                    let remote = self.remote.take().expect("just used");
                    self.adopt(remote)?;
                }
                if self.accepted_epoch() != before || self.accepted_revision() != revision {
                    self.reseal_from(index, true)
                } else {
                    Err(refused())
                }
            }
            "supersedes_unknown" if self.state.outbox[index].rewrite => {
                // A rewrite keeps its cover or writes nothing; the version
                // waits for review (§9).
                let rejected = self.take_outgoing(index);
                let rid = rejected.record.body.rid;
                if let Some(local) = self.state.objects.get(&rid).and_then(|o| o.local.clone()) {
                    self.hold_file(rid, local);
                }
                self.reseal_replacing_or_end(index, &rejected.record)
            }
            "supersedes_unknown" => {
                // Drop the covers the server can't return (§14).
                let record = self.state.outbox[index].record.clone();
                let mut kept = Vec::new();
                for cover in record.body.supersedes.iter() {
                    // Pruning takes an operation a writer's view still
                    // holds, and the cover goes with it (§19).
                    let found = match service
                        .client()
                        .chain_position(
                            self.state.workspace,
                            self.state.domain,
                            cover.device,
                            cover.counter,
                        )
                        .await
                    {
                        Err(SyncError::Refused { code, .. }) if code == "pruned" => None,
                        found => found?,
                    };
                    let exists = found.is_some_and(|entry| match entry.record {
                        EntryRecord::Operation(op) => {
                            op.body.counter == cover.counter && op.body.rid == record.body.rid
                        }
                        _ => false,
                    }) || self.state.outbox[..index].iter().any(|o| {
                        o.record.body.device == cover.device
                            && o.record.body.counter == cover.counter
                    });
                    if exists {
                        kept.push(cover.clone());
                    }
                }
                if kept.len() == record.body.supersedes.len() {
                    return Err(refused());
                }
                if kept.is_empty() {
                    // With no cover left it would class as a patch, and
                    // any cover it could name now replaces a version the
                    // device never read: a text-mode note merges what it
                    // pulls, and a file's version waits for review (§14).
                    let rejected = self.take_outgoing(index);
                    self.hold_uncovered_edit(&rejected.record);
                    return self.reseal_replacing_or_end(index, &rejected.record);
                }
                self.recover(index, kept)
            }
            "supersedes_incomplete" => {
                // An earlier version this device wrote still stands on the
                // server, and the journal hasn't seen it yet, such as while
                // a second download of the workspace runs. The change waits
                // for your choice, and the others go out (§14).
                let rejected = self.take_outgoing(index);
                self.hold_uncovered_edit(&rejected.record);
                self.reseal_replacing_or_end(index, &rejected.record)
            }
            "rid_domain_mismatch" => {
                // Noura 0.7.1 signed the answer to a conflict in a
                // restricted folder for the whole workspace, and stopped
                // here for good. The conflict asks again.
                let rejected = self.take_outgoing(index);
                self.reseal_replacing_or_end(index, &rejected.record)
            }
            "policy_regressed" => {
                self.refresh(service).await?;
                self.reseal_from(index, false)
            }
            "policy_stale" => {
                // Signed under a revision at which the device couldn't
                // write, such as a viewer's edit before the change that
                // made it an editor: sealed again under the policy it
                // accepts now, if that one moved on (§13).
                let revision = self.accepted_revision();
                self.refresh(service).await?;
                if self.accepted_revision() == revision {
                    return Err(refused());
                }
                self.reseal_from(index, false)
            }
            "chain_conflict" => {
                let head = record_detail
                    .as_deref()
                    .and_then(|d| ChainConflictDetail::from_bytes(d).ok());
                let acked = self.state.own.acked.map_or(0, |(c, _, _)| c);
                match head {
                    Some(head)
                        if head.counter > acked || !self.waiting_through(acked).is_empty() =>
                    {
                        self.compare_own_chain(service).await?;
                        Ok(())
                    }
                    Some(head) if head.counter < acked => {
                        Err(SyncError::Check("sync_server_rollback"))
                    }
                    _ => Err(refused()),
                }
            }
            "snapshot_required" | "quota_exceeded"
                if self.is_text_update(&self.state.outbox[index].record) =>
            {
                // The document holds the patch, so a snapshot takes its
                // place and carries it (§14). The journal gives the patch
                // up only then, as a closed note rebuilds from the journal.
                let rejected = self.take_outgoing(index);
                self.snapshot_required(rejected.record.body.rid)?;
                self.forget_text_record(&rejected.record)?;
                self.reseal_replacing(index, &rejected.record)
            }
            "quota_exceeded" => self.wait_for_space(index),
            "over_plan" => {
                self.over_plan_now();
                Ok(())
            }
            "conflict_limit" | "snapshot_required" => {
                // The change stays local, and the next record, if any,
                // takes its place.
                let rejected = self.take_outgoing(index);
                self.hold_refused_snapshot(&rejected.record)?;
                self.keep_local(&rejected.record, record_code == "conflict_limit");
                self.reseal_replacing_or_end(index, &rejected.record)
            }
            "blob_incomplete" => self.blob_incomplete(service, index, refused()).await,
            "forbidden" => {
                // The device's write access is gone: drop what waits. The
                // files keep their changes, and sign again once it can
                // write (§14).
                while self.state.outbox.len() > index {
                    let dropped = self.take_outgoing(index);
                    if dropped.rewrite {
                        continue;
                    }
                    self.hold_refused_snapshot(&dropped.record)?;
                    self.keep_local(&dropped.record, false);
                    self.resend_text_later(&dropped.record);
                }
                self.state.own.head = self
                    .state
                    .outbox
                    .last()
                    .map(|o| (o.record.body.counter, o.record.digest()))
                    .or(self.state.own.acked.map(|(c, d, _)| (c, d)));
                // Capture holds what it would sign from here on.
                if let Err(error) = self.refresh(service).await {
                    tracing::warn!(%error, "the policy didn't refresh after a refusal");
                }
                Ok(())
            }
            _ => Err(refused()),
        }
    }

    fn accepted_epoch(&self) -> Option<Digest> {
        self.state.epochs.last().map(|e| e.digest())
    }

    fn accepted_revision(&self) -> u64 {
        // Each domain's verified policy follows the journal's on its own
        // time, and a page is judged against that one.
        match &self.remote {
            Some(remote) => remote.policy.head().0,
            None => self.state.policy.last().map_or(0, |c| c.body.revision),
        }
    }

    /// Re-seals the record at `index` with other covers, then the later
    /// ones, which counts toward the cap.
    fn recover(&mut self, index: usize, covers: Vec<Cover>) -> Result<(), SyncError> {
        self.reseal_covering(index, false, None, Some(covers))
    }

    /// Puts the outbox's record at `index`, the one after a rejected
    /// record, at the rejected record's position, naming it in
    /// `previous_attempt`, then re-seals the later ones (§14). The
    /// replacement doesn't count toward the cap.
    fn reseal_replacing(
        &mut self,
        index: usize,
        rejected: &Signed<Operation>,
    ) -> Result<(), SyncError> {
        self.reseal(
            index,
            true,
            Some((rejected.body.counter, rejected.digest())),
        )
    }

    /// Keeps the change a refused record carried in its file, so the next
    /// capture signs it again: after `conflict_limit` as a resolution that
    /// covers every live branch (§14).
    fn keep_local(&mut self, record: &Signed<Operation>, cover_all: bool) {
        let rid = record.body.rid;
        let live = self.live_states(&rid);
        let Some(object) = self.state.objects.get_mut(&rid) else {
            return;
        };
        if let Some(local) = object.local.as_mut() {
            local.revision = Digest::ZERO;
            local.size = u64::MAX;
        }
        if object.base.is_none() {
            object.base = live
                .into_iter()
                .max_by_key(|key| object.states.get(key).and_then(|s| s.seq).unwrap_or(0));
        }
        object.cover_all |= cover_all;
        object.delete_again |= record.body.delete;
    }

    /// Keeps a refused record's change in its file, for review when the
    /// state it started from is gone from the server.
    fn hold_uncovered_edit(&mut self, record: &Signed<Operation>) {
        let rid = record.body.rid;
        let file = self
            .state
            .objects
            .get(&rid)
            .filter(|object| object.text.is_none())
            .and_then(|object| object.local.clone());
        let deleted = self.synced_path_of(&rid).filter(|_| record.body.delete);
        match (file, deleted) {
            (Some(local), _) => self.hold_file(rid, local),
            // The version you hold is the file's absence, which waits for
            // you the same way.
            (None, Some(path)) => {
                self.state.held.insert(
                    rid,
                    Held {
                        path,
                        revision: Digest::ZERO,
                        copy: false,
                        unread: false,
                    },
                );
            }
            (None, None) => self.keep_local(record, false),
        }
    }

    /// The server has no space for the outbox's record at `index`: the
    /// change stays local, the next capture signs it again, and the next
    /// record takes its place (§20).
    /// Notes that the server answered `over_plan`: pushes stop, and the
    /// device tries again once a minute (§20).
    fn over_plan_now(&mut self) {
        self.state.over_plan = true;
        self.plan_checked = Some(std::time::Instant::now());
        self.usage_checked = None;
    }

    fn wait_for_space(&mut self, index: usize) -> Result<(), SyncError> {
        let rejected = self.take_outgoing(index);
        self.hold_refused_snapshot(&rejected.record)?;
        self.keep_local(&rejected.record, false);
        self.state
            .waiting_for_space
            .insert(rejected.record.body.rid);
        self.usage_checked = None;
        self.reseal_replacing_or_end(index, &rejected.record)
    }

    /// Puts the next record, if any, at a dropped record's position.
    pub(super) fn reseal_replacing_or_end(
        &mut self,
        index: usize,
        rejected: &Signed<Operation>,
    ) -> Result<(), SyncError> {
        if index < self.state.outbox.len() {
            return self.reseal_replacing(index, rejected);
        }
        self.state.own.head = self
            .state
            .outbox
            .last()
            .map(|o| (o.record.body.counter, o.record.digest()))
            .or(self.state.own.acked.map(|(c, d, _)| (c, d)));
        Ok(())
    }

    /// Writes again, under the current epoch, each object where a record
    /// under an epoch a replacement skipped is live (§9): this device's own
    /// records at once, and other devices' records it can read once the
    /// random wait passes, skipping any that a rewrite covered meanwhile.
    /// Each is a state operation covering that record and this device's own
    /// highest live operation on the object, so the server neither counts
    /// it as a patch nor answers `supersedes_incomplete`.
    fn rewrite_skipped(&mut self) -> Result<usize, SyncError> {
        let mut written = 0;
        if !self.state.rewrite_epochs.is_empty() {
            let epochs: BTreeSet<u64> = self.state.rewrite_epochs.drain(..).collect();
            written += self.rewrite_text(&epochs)?;
            written += self.rewrite_under(&epochs, true)?;
        }
        if !self.state.rewrite_others.is_empty() && unix_now() >= self.state.rewrite_due {
            let epochs: BTreeSet<u64> = self.state.rewrite_others.drain(..).collect();
            written += self.rewrite_under(&epochs, false)?;
        }
        Ok(written)
    }

    /// Sets the longest random wait before the device signs a checkpoint
    /// that fell due; [`CHECKPOINT_WAIT`] by default.
    #[cfg(feature = "test-hooks")]
    pub fn set_checkpoint_wait(&mut self, wait: std::time::Duration) {
        self.checkpoint_wait = wait;
        let latest = unix_now() + wait.as_secs();
        let frames = self.state.restricted.values_mut().map(|f| &mut f.log);
        for log in std::iter::once(&mut self.state.log).chain(frames) {
            let checkpoints = &mut log.checkpoints;
            if checkpoints.sign_at.is_some_and(|at| at > latest) {
                checkpoints.sign_at = Some(latest);
            }
        }
    }

    /// The latest checkpoint this device accepted in the domain's log.
    pub fn latest_checkpoint(&self) -> Option<&Signed<sync_protocol::records::Checkpoint>> {
        self.state
            .log
            .checkpoints
            .accepted
            .as_ref()
            .map(|a| &a.record)
    }

    /// The checkpoints in the log that failed a check, as reported (§17).
    #[cfg(feature = "test-hooks")]
    pub fn checkpoint_failures(&self) -> &[crate::sync::checkpoints::Failure] {
        &self.state.log.checkpoints.failures
    }

    /// How many records the chain verifier keeps state for, which stays
    /// within one checkpoint interval (§14).
    #[cfg(feature = "test-hooks")]
    pub fn verifier_retained(&self) -> usize {
        self.state.log.verifier.retained()
    }

    /// The devices whose forked chain holds the cursor (§14).
    #[cfg(feature = "test-hooks")]
    pub fn forked_devices(&self) -> Vec<Id> {
        self.state.log.forked.keys().copied().collect()
    }

    /// Whether the chain verifier ignores `digest`, a record of `device` on
    /// the other branch of a settled fork (§14).
    #[cfg(feature = "test-hooks")]
    pub fn ignores_record(&self, device: &Id, digest: &Digest) -> bool {
        self.state.log.verifier.ignores(device, digest)
    }

    /// Signs and pushes a checkpoint once the device has applied the log
    /// past the due point the server published and its random wait passed
    /// with none arriving (§17). A device that can't write the domain, or
    /// that an unrecorded removal holds (§9), signs none. A checkpoint the
    /// server answers with `checkpoint_stale` or `checkpoint_not_due` is
    /// dropped, and the device waits for the next due point. Returns
    /// whether one committed.
    async fn sign_checkpoint(&mut self, service: &mut SyncService) -> Result<bool, SyncError> {
        let device = self.credentials.keys.device();
        let cursor = self.state.log.cursor;
        let due = self.state.log.checkpoints.due;
        let Some(remote) = self.remote.as_ref() else {
            return Ok(false);
        };
        let writes = remote
            .policy
            .head_snapshot()
            .can_write(&device, &self.state.domain);
        let pending = self.state.log.judge.rotation_pending(&remote.policy);
        if !crate::sync::checkpoints::may_sign(due, cursor, writes, self.state.removal_hold)
            || self.stopped.is_some()
            || self.state.ended.is_some()
            || pending
        {
            self.state.log.checkpoints.sign_at = None;
            return Ok(false);
        }
        let now = unix_now();
        let sign_at = match self.state.log.checkpoints.sign_at {
            Some(at) => at,
            None => {
                let at = now
                    + super::heads::random_wait(&(std::time::Duration::ZERO..self.checkpoint_wait))
                        .as_secs();
                self.state.log.checkpoints.sign_at = Some(at);
                self.save()?;
                at
            }
        };
        if now < sign_at {
            return Ok(false);
        }
        let Some(remote) = self.remote.as_ref() else {
            return Ok(false);
        };
        let Some(bundle) = self.state.log.checkpoints.sign(
            self.state.workspace,
            self.state.domain,
            cursor,
            self.state.log.retention_floor,
            &self.state.log.live,
            &remote.policy,
            device,
            self.credentials.keys.signing(),
        ) else {
            self.state.log.checkpoints.sign_at = None;
            return Ok(false);
        };
        let pushed = service
            .client()
            .push(
                self.state.workspace,
                vec![RecordRef::CheckpointBundle(bundle)],
            )
            .await;
        self.state.log.checkpoints.sign_at = None;
        let committed = match pushed {
            Ok(_) => true,
            Err(SyncError::Refused { code, .. })
                if code == "checkpoint_stale" || code == "checkpoint_not_due" =>
            {
                false
            }
            Err(error) => return Err(error),
        };
        // The next page names the next due point.
        self.state.log.checkpoints.due = 0;
        self.save()?;
        Ok(committed)
    }

    /// Sets the longest random wait before the device writes again other
    /// devices' records under a skipped epoch; [`REWRITE_WAIT`] by default.
    #[cfg(feature = "test-hooks")]
    pub fn set_rewrite_wait(&mut self, wait: std::time::Duration) {
        self.rewrite_wait = wait;
        if self.state.rewrite_due > unix_now() + wait.as_secs() {
            self.state.rewrite_due = unix_now() + wait.as_secs();
        }
    }

    /// Writes again each object with a live record under `epochs`, this
    /// device's own when `own`, else another device's that opened here.
    fn rewrite_under(
        &mut self,
        epochs: &BTreeSet<u64>,
        own_records: bool,
    ) -> Result<usize, SyncError> {
        let own = self.credentials.keys.device();
        let rids: Vec<Id> = self.state.objects.keys().copied().collect();
        let mut written = 0;
        for rid in rids {
            let object = &self.state.objects[&rid];
            if object.domain != self.active || object.text.is_some() {
                continue;
            }
            let live: BTreeSet<OpKey> = self.live_states(&rid).into_iter().collect();
            let Some((key, content)) = live.iter().find_map(|key| {
                let info = object.states.get(key)?;
                ((key.device == own) == own_records && epochs.contains(&info.epoch))
                    .then(|| info.content.clone().map(|c| (*key, c)))?
            }) else {
                continue;
            };
            if !own_records && self.state.held.contains_key(&rid) {
                continue;
            }
            let mut view = BTreeSet::from([key]);
            view.extend(live.iter().filter(|k| k.device == own).copied());
            let covers = self.covers_of(&rid, &view);
            let before = self.state.outbox.len();
            if content.delete {
                self.sign_delete(rid, covers, Gone::by_sync())?;
            } else {
                let body = self.content_body(&rid, &key, &BTreeMap::new())?;
                let path = self.state.objects[&rid]
                    .local
                    .as_ref()
                    .map_or(content.path.clone(), |l| l.path.clone());
                let found = match self.found_on_disk(&path) {
                    Ok(found) if found.revision == content.revision => found,
                    _ => Found {
                        file: local_core::SyncedFile {
                            relative_path: content.path.clone(),
                            size: body.len(),
                            modified_ns: 0,
                            file_id: None,
                        },
                        revision: content.revision,
                        object_id: content.object_id.clone(),
                        text_id: content.object_id.clone(),
                        bytes: body.bytes().map(<[u8]>::to_vec),
                    },
                };
                let cleared = self.clear_again(&rid, &found)?;
                self.sign_file(rid, cleared, covers)?;
            }
            for outgoing in &mut self.state.outbox[before..] {
                outgoing.rewrite = true;
            }
            written += 1;
        }
        Ok(written)
    }

    /// Takes the record at `index` out of the outbox, with what the device
    /// kept for it: the record never reached the server.
    pub(super) fn take_outgoing(&mut self, index: usize) -> Outgoing {
        let outgoing = self.state.outbox.remove(index);
        if let Some(blob) = &outgoing.upload {
            self.journal.forget(&state::upload_path(&blob.blob));
        }
        self.forget_own(&outgoing.record);
        outgoing
    }

    /// Forgets a record of this device that never reached the server.
    fn forget_own(&mut self, record: &Signed<Operation>) {
        let key = OpKey {
            device: record.body.device,
            counter: record.body.counter,
        };
        // The file goes back to the state the record started from, so a
        // version that arrived meanwhile stays a version of its own (§16).
        let started = self.base_of(&record.body.rid, &key);
        if let Some(object) = self.state.objects.get_mut(&record.body.rid) {
            object.states.remove(&key);
            if object.base == Some(key) {
                object.base = started;
            }
        }
        self.recount_own(&record.body.rid);
    }

    /// Pulls the domain once (§15): checks the page against the cursor,
    /// fetches the policy and keys first when the page names a revision or
    /// an epoch the device hasn't accepted, checks every record before it
    /// decrypts it, applies the changes, and only then advances the cursor.
    /// A failed check applies nothing and keeps the cursor. A record under
    /// an epoch whose key the device doesn't hold yet holds the cursor
    /// without counting it as unreadable (§13). Returns how many other
    /// devices' records it applied, and whether it waits for a key.
    pub async fn pull(
        &mut self,
        service: &mut SyncService,
        wait_seconds: u32,
    ) -> Result<(usize, bool), SyncError> {
        self.pull_until(service, wait_seconds, &tokio::sync::Notify::new())
            .await
    }

    async fn pull_until(
        &mut self,
        service: &mut SyncService,
        wait_seconds: u32,
        wake: &tokio::sync::Notify,
    ) -> Result<(usize, bool), SyncError> {
        let moving: BTreeSet<Id> = self.state.deferred_moves.keys().copied().collect();
        // The server may hold what a push without an answer sent, and that
        // can't come back.
        if self.sending.unanswered && self.active.is_none() && !self.halted() {
            Box::pin(self.compare_every_chain(service)).await?;
            self.sending.unanswered = false;
        }
        let revision = self.accepted_revision();
        self.start_look();
        let pulled = Box::pin(self.pull_pages(service, wait_seconds, wake)).await?;
        self.note_look(revision);
        self.end_stalled_moves(&moving, pulled.1)?;
        self.text_pulled();
        Ok(pulled)
    }

    async fn pull_pages(
        &mut self,
        service: &mut SyncService,
        wait_seconds: u32,
        wake: &tokio::sync::Notify,
    ) -> Result<(usize, bool), SyncError> {
        // Only the rewind itself pulls while the device is halted.
        if self.halted() && !self.matching {
            return Ok((0, false));
        }
        if self.active.is_none() {
            Box::pin(self.sync_domains(service)).await?;
            if !self.loaded_domains().is_empty() {
                return Box::pin(self.pull_every_domain(service, wait_seconds, wake)).await;
            }
        }
        if self.state.bootstrap {
            Box::pin(self.bootstrap(service)).await?;
            self.state.bootstrap = false;
            self.save()?;
        }
        // An entry the device learned of before this request is owed by
        // the head of the page it answers; one it learns of while handling
        // the page, by the next page's (§8, §9).
        self.armed = self
            .state
            .log
            .wanted
            .iter()
            .map(|w| (w.epoch, w.number))
            .collect();
        let cursors = || {
            vec![PullCursor {
                domain: self.state.domain,
                after: self.state.log.cursor,
            }]
        };
        let workspace = self.state.workspace;
        let asked = sending::Moment::now();
        let answered = if wait_seconds == 0 {
            Some(Box::pin(service.client().pull(workspace, cursors(), 0)).await?)
        } else {
            let request = Box::pin(service.client().pull(workspace, cursors(), wait_seconds));
            tokio::select! {
                response = request => Some(response?),
                () = wake.notified() => None,
            }
        };
        // Woken while it waited, the round still pulls once, without
        // waiting; dropping the waiting request changed nothing.
        let response = match answered {
            Some(response) if wait_seconds > 0 => {
                self.sending.answered = Some(asked);
                response
            }
            answered => {
                let response = match answered {
                    Some(response) => response,
                    None => Box::pin(service.client().pull(workspace, cursors(), 0)).await?,
                };
                self.sending.answered = Some(sending::Moment::now());
                response
            }
        };
        let page = response
            .pages
            .0
            .into_iter()
            .find(|p| p.domain == self.state.domain)
            .ok_or(SyncError::Check("sync_chain_gap"))?;
        let taken = Box::pin(self.take_page(service, page)).await?;
        self.sending.unread = taken.1;
        Ok(taken)
    }

    /// Pulls every domain the device reads in one request (§15). Restricted
    /// domains go first, so their roots stand before a workspace object
    /// beneath one finds its place.
    async fn pull_every_domain(
        &mut self,
        service: &mut SyncService,
        wait_seconds: u32,
        wake: &tokio::sync::Notify,
    ) -> Result<(usize, bool), SyncError> {
        let domains = self.loaded_domains();
        for domain in &domains {
            self.swap_domain(*domain);
            let loaded = if self.state.bootstrap {
                match Box::pin(self.bootstrap(service)).await {
                    Ok(_) => {
                        self.state.bootstrap = false;
                        self.save()
                    }
                    Err(error) => Err(error),
                }
            } else {
                Ok(())
            };
            self.swap_domain(*domain);
            loaded?;
        }
        if self.state.bootstrap {
            Box::pin(self.bootstrap(service)).await?;
            self.state.bootstrap = false;
            self.save()?;
        }
        let mut cursors = vec![PullCursor {
            domain: self.state.domain,
            after: self.state.log.cursor,
        }];
        self.armed = wanted_entries(&self.state.log);
        for domain in &domains {
            self.swap_domain(*domain);
            self.armed = wanted_entries(&self.state.log);
            cursors.push(PullCursor {
                domain: *domain,
                after: self.state.log.cursor,
            });
            self.swap_domain(*domain);
        }
        let workspace = self.state.workspace;
        let asked = sending::Moment::now();
        let answered = if wait_seconds == 0 {
            Some(Box::pin(service.client().pull(workspace, cursors.clone(), 0)).await?)
        } else {
            let request = Box::pin(
                service
                    .client()
                    .pull(workspace, cursors.clone(), wait_seconds),
            );
            tokio::select! {
                response = request => Some(response?),
                () = wake.notified() => None,
            }
        };
        let response = match answered {
            Some(response) if wait_seconds > 0 => {
                self.sending.answered = Some(asked);
                response
            }
            answered => {
                let response = match answered {
                    Some(response) => response,
                    None => Box::pin(service.client().pull(workspace, cursors, 0)).await?,
                };
                self.sending.answered = Some(sending::Moment::now());
                response
            }
        };
        let mut pages = response.pages.0;
        let (mut applied, mut waiting) = (0, false);
        for domain in &domains {
            let index = pages
                .iter()
                .position(|p| p.domain == *domain)
                .ok_or(SyncError::Check("sync_chain_gap"))?;
            let page = pages.swap_remove(index);
            self.swap_domain(*domain);
            let taken = Box::pin(self.take_page(service, page)).await;
            self.swap_domain(*domain);
            let (count, waits) = taken?;
            applied += count;
            waiting |= waits;
            if waits {
                self.sending.keyless.insert(*domain);
            }
        }
        let page = pages
            .into_iter()
            .find(|p| p.domain == self.state.domain)
            .ok_or(SyncError::Check("sync_chain_gap"))?;
        let (count, waits) = Box::pin(self.take_page(service, page)).await?;
        self.sending.unread = waits;
        Ok((applied + count, waiting || waits))
    }

    /// Handles a frame of the realtime channel (§23). A records frame that
    /// follows straight on from the cursor goes through every check a
    /// pulled page does, and the cursor moves to its last entry only after
    /// every file change reaches disk; a gap, a frame inside the cursor, a
    /// notify of a later head, a frame that fails a check, or a restore
    /// generation the device hasn't seen sends the device to pull. A frame
    /// the cursor already covers changes nothing. A policy or key hint
    /// fetches the policy and keys, so they arrive before the next push,
    /// and an account chain hint reads that chain.
    pub async fn on_frame(
        &mut self,
        service: &mut SyncService,
        frame: &Frame,
    ) -> Result<FrameOutcome, SyncError> {
        if self.state.ended.is_some() || self.paused {
            return Ok(FrameOutcome::default());
        }
        if let Frame::Restored { restore_generation } = frame {
            self.frame_generation = Some(*restore_generation);
        }
        // A device that waits for a comparison or a rewind, or that a stop
        // or a rollback holds, takes no frame (§14). Only a new generation
        // gets through, and its round compares.
        if self.halted() {
            if matches!(frame, Frame::Restored { restore_generation }
                if *restore_generation > self.state.generation)
            {
                Box::pin(self.restore_gate(service)).await?;
            }
            return Ok(FrameOutcome::default());
        }
        // After a push without an answer, only a pull compares first what
        // the server holds.
        if self.active.is_none()
            && self.sending.unanswered
            && matches!(frame, Frame::Records { .. } | Frame::Notify { .. })
        {
            return Box::pin(self.pull_after_frame(service)).await;
        }
        // A restricted domain's frames take the same path in that domain.
        if self.active.is_none()
            && let Frame::Records { domain, .. } | Frame::Notify { domain, .. } = frame
            && self.parked.get(domain).is_some_and(|r| r.remote.is_some())
        {
            let domain = *domain;
            self.swap_domain(domain);
            let outcome = Box::pin(self.on_frame(service, frame)).await;
            self.swap_domain(domain);
            return outcome;
        }
        let current = self.frame_generation == Some(self.state.generation)
            && service.client().restore_generation() <= self.state.generation;
        match frame {
            Frame::Restored { restore_generation } => {
                if *restore_generation == self.state.generation {
                    return Ok(FrameOutcome::default());
                }
                // The generation's verdict comes from the pull, whose
                // pages carry it as the server's claim (§14).
                Box::pin(self.pull_after_frame(service)).await
            }
            Frame::Records {
                domain,
                previous_seq,
                checkpoint_due,
                entries,
            } if *domain == self.state.domain => {
                let (Some(first), Some(last)) = (entries.first(), entries.last()) else {
                    return Box::pin(self.pull_after_frame(service)).await;
                };
                let cursor = self.state.log.cursor;
                let action = records_frame_action(cursor, *previous_seq, first.seq, last.seq);
                match action {
                    FrameAction::Ignore if current => Ok(FrameOutcome::default()),
                    FrameAction::Apply
                        if current && records_frame_is_well_formed(*previous_seq, entries) =>
                    {
                        let page = Page {
                            domain: *domain,
                            status: PageStatus::Ok,
                            after: cursor,
                            complete_through: last.seq,
                            // The frame says nothing of later entries; the
                            // head the device saw last still stands.
                            head: last.seq.max(self.state.log.head),
                            retention_floor: self.state.log.retention_floor,
                            checkpoint_seq: self.state.log.checkpoint_seq,
                            restore_generation: self.state.generation,
                            policy_revision: self.accepted_revision(),
                            checkpoint_due: *checkpoint_due,
                            entries: entries.clone(),
                        };
                        // A frame names no head, so it bounds none of the
                        // entries the log waits for: the next pull's page
                        // does (§8, §9).
                        self.armed = BTreeSet::new();
                        match Box::pin(self.take_page(service, page)).await {
                            Ok((applied, false)) => Ok(FrameOutcome {
                                applied,
                                pulled: false,
                            }),
                            // A frame that fails a check, or whose key
                            // hasn't arrived, counts like such a page: the
                            // cursor stays and the device pulls.
                            Ok((_, true)) | Err(_) => {
                                Box::pin(self.pull_after_frame(service)).await
                            }
                        }
                    }
                    _ => Box::pin(self.pull_after_frame(service)).await,
                }
            }
            Frame::Notify { domain, head, .. }
                if *domain == self.state.domain && *head > self.state.log.cursor =>
            {
                Box::pin(self.pull_after_frame(service)).await
            }
            Frame::PolicyChanged { revision } if *revision > self.accepted_revision() => {
                Box::pin(self.refresh(service)).await?;
                Ok(FrameOutcome::default())
            }
            Frame::KeysChanged => {
                match Box::pin(self.refresh(service)).await {
                    // An envelope still on its way arrives with a later
                    // hint or pull.
                    Ok(()) | Err(SyncError::KeyMissing) => {}
                    Err(error) => return Err(error),
                }
                Ok(FrameOutcome::default())
            }
            Frame::AccountChanged {
                account, genesis, ..
            } => {
                Box::pin(service.follow_account(*account, *genesis)).await?;
                Ok(FrameOutcome::default())
            }
            Frame::Presence { record } => {
                self.take_presence(record, std::time::Instant::now());
                Ok(FrameOutcome::default())
            }
            Frame::PresenceGone { device, session } => {
                self.presence_gone(*device, *session);
                Ok(FrameOutcome::default())
            }
            Frame::Error {
                rejected_type,
                code,
                ..
            } => {
                tracing::warn!(code = %code.as_str(), "the realtime channel refused a frame");
                if *rejected_type == 2 {
                    self.presence_refused(service, code.as_str()).await?;
                }
                Ok(FrameOutcome::default())
            }
            _ => Ok(FrameOutcome::default()),
        }
    }

    /// A pull without waiting, in place of a frame.
    async fn pull_after_frame(
        &mut self,
        service: &mut SyncService,
    ) -> Result<FrameOutcome, SyncError> {
        let applied = match self.pull(service, 0).await {
            Ok((applied, _)) => applied,
            // The page named a new generation: the device compares now.
            Err(SyncError::Check("sync_restore_generation")) => {
                self.restore_gate(service).await?;
                0
            }
            Err(error) => {
                self.note_failure(error.clone_check())?;
                return Err(error);
            }
        };
        Ok(FrameOutcome {
            applied,
            pulled: true,
        })
    }

    /// Checks a page of the workspace domain, verifies its records and
    /// applies them, then advances the cursor once every file change
    /// reached disk (§15).
    async fn take_page(
        &mut self,
        service: &mut SyncService,
        page: Page,
    ) -> Result<(usize, bool), SyncError> {
        self.check_page(&page)?;
        match page.status {
            PageStatus::Ok => {}
            PageStatus::Forbidden | PageStatus::NotFound if self.active.is_some() => {
                // Losing a restricted domain ends only that domain: its
                // files stay, and the next round no longer pulls it.
                return self.refresh_policy(service).await.map(|()| (0, false));
            }
            PageStatus::Forbidden | PageStatus::NotFound => {
                // Once a change it accepted took its access or deleted the
                // domain, the device stops pulling it (§15).
                if self.refresh_policy(service).await.is_ok()
                    && let Some(ended) = self.access_ended()
                {
                    self.state.ended = Some(ended);
                    self.save()?;
                    return Ok((0, false));
                }
                self.refresh(service).await?;
                return Err(SyncError::Refused {
                    code: format!("{:?}", page.status).to_lowercase(),
                    status: 200,
                    detail: None,
                });
            }
            // A member or grantee back after a removal holds a cursor below
            // the floor its new approval or grant set: it loads the domain
            // from a checkpoint at or above the floor (§9, §18).
            PageStatus::BeforeHistoryFloor => {
                self.state.bootstrap = true;
                self.save()?;
                return Ok((0, false));
            }
            // The floor passed the cursor: the device loads what it lacks
            // from the latest checkpoint (§18).
            PageStatus::Compacted => {
                // Its buckets write files before the journal maps them, so
                // capture waits through a kill as in any bootstrap (§15).
                self.state.bootstrap = true;
                self.save()?;
                let loaded = self.bootstrap_above(service, page.retention_floor).await;
                // A lost connection resumes; a failed check keeps the cursor,
                // so a false report doesn't leave the device bootstrapping.
                if matches!(loaded, Ok(_) | Err(SyncError::Check(_))) {
                    self.state.bootstrap = false;
                    self.save()?;
                }
                if !loaded? {
                    return Err(SyncError::Check("sync_manifest_rollback"));
                }
                return Ok((0, false));
            }
        }
        let accepted = self.accepted_revision();
        let above = page.policy_revision > accepted
            || page.entries.iter().any(
                |e| matches!(&e.record, EntryRecord::Policy(entry) if entry.revision > accepted),
            );
        let unknown_epoch = page.entries.iter().any(|e| match &e.record {
            EntryRecord::Epoch(epoch) => !self
                .state
                .epochs
                .iter()
                .any(|accepted| accepted.digest() == epoch.digest()),
            EntryRecord::Operation(op) => !self.keys.contains_key(&op.body.epoch),
            _ => false,
        });
        // The latest policy entry before the first epoch entry the device
        // hasn't accepted, which judges its envelope's wrapper (§9).
        self.entry_hint = None;
        let mut latest_entry = self.state.log.judge.latest_policy_entry();
        for entry in page.entries.iter() {
            match &entry.record {
                EntryRecord::Policy(policy) => latest_entry = Some(policy.revision),
                EntryRecord::Epoch(epoch)
                    if !self
                        .state
                        .epochs
                        .iter()
                        .any(|accepted| accepted.digest() == epoch.digest()) =>
                {
                    self.entry_hint = latest_entry;
                    break;
                }
                _ => {}
            }
        }
        if above || unknown_epoch || self.remote.is_none() {
            match self.refresh(service).await {
                Ok(()) => {}
                // An envelope still on its way isn't a failure: the device
                // holds its cursor until the key arrives (§9, §13).
                Err(SyncError::KeyMissing) if unknown_epoch => {
                    return Ok((0, true));
                }
                // The device holds the key of every epoch here. Its latest
                // envelope only waits again, since the wrapper lost its
                // access, so it takes the policy (§9).
                Err(SyncError::KeyMissing) => {
                    let remote = self.remote.take().ok_or(SyncError::KeyMissing)?;
                    self.adopt(remote)?;
                }
                Err(error) => return Err(error),
            }
        }
        self.settle_forks(service).await?;
        let extra = self.fetch_hidden_checkpoints(service, &page).await?;
        let mut checked = match self.judge_page(service, &page, &extra).await? {
            Some(checked) => checked,
            None => return Ok((0, true)),
        };
        let fetched = self.fetch_blobs(service, &checked).await?;
        let inline_bytes: u64 = checked
            .records
            .iter()
            .filter(|r| {
                r.op.body.device != self.credentials.keys.device()
                    && !matches!(
                        &r.payload,
                        Some(Payload {
                            kind: PayloadKind::File {
                                content: Content::Blob(_),
                                ..
                            } | PayloadKind::TextSnapshot {
                                content: Content::Blob(_),
                                ..
                            } | PayloadKind::TextUpdate {
                                content: Content::Blob(_),
                                ..
                            },
                            ..
                        })
                    )
            })
            .map(|r| r.op.body.ciphertext.0.len() as u64)
            .sum();
        let inline_files = checked
            .records
            .iter()
            .filter(|r| {
                r.op.body.device != self.credentials.keys.device()
                    && matches!(
                        &r.payload,
                        Some(Payload {
                            kind: PayloadKind::File {
                                content: Content::Inline { .. },
                                ..
                            },
                            ..
                        })
                    )
            })
            .count();
        let walks = std::mem::take(&mut checked.walks);
        if !checked.records.is_empty() {
            self.open_page(page.complete_through)?;
        }
        let Checked { log, records, .. } = checked;
        let applied = self.with_page_log(log, |sync| {
            let applied = sync.apply_records(records, fetched)?;
            sync.retry_waiting()?;
            Ok(applied)
        });
        self.clear_downloads();
        let applied = applied?;
        if applied > 0 && (inline_files > 0 || inline_bytes > 0) {
            self.progress.note_pull_inline(inline_files, inline_bytes);
        }
        #[cfg(feature = "test-hooks")]
        if self.killed_after_page {
            self.lose_saves();
        }
        for (digest, at, own) in walks {
            let differing = self.walk_manifest(service, at, &own).await;
            self.state.log.checkpoints.set_differing(&digest, differing);
        }
        self.state.log.cursor = page.complete_through;
        self.state.log.checkpoints.due = page.checkpoint_due;
        self.state.log.head = self.state.log.head.max(page.head);
        self.state.log.checkpoint_seq = self.state.log.checkpoint_seq.max(page.checkpoint_seq);
        self.state.log.retention_floor = self.state.log.retention_floor.max(page.retention_floor);
        self.settle_sent();
        self.save()?;
        self.close_page()?;
        Ok((applied, false))
    }

    /// Notes on disk, before a page writes any file, that the files may
    /// run ahead of the state file until the cursor reaches `through`, so
    /// a restart doesn't take them for new local files.
    fn open_page(&mut self, through: u64) -> Result<(), SyncError> {
        if self
            .applying
            .get(&self.state.domain)
            .is_some_and(|reached| *reached >= through)
        {
            return Ok(());
        }
        self.applying.insert(self.state.domain, through);
        Ok(self.journal.write(journal::APPLYING_FILE, &self.applying)?)
    }

    /// Clears the note of [`Self::open_page`] once the state file holds
    /// the cursor it named.
    fn close_page(&mut self) -> Result<(), SyncError> {
        let cursor = self.state.log.cursor;
        let domain = self.state.domain;
        if self.applying.get(&domain).is_some_and(|t| *t <= cursor) {
            self.applying.remove(&domain);
            self.journal.write(journal::APPLYING_FILE, &self.applying)?;
        }
        Ok(())
    }

    /// Clears the note of [`Self::open_page`] when the domain's log starts
    /// again: the restored log may never reach the sequence it named, and
    /// the rewind matches the files that page left.
    fn drop_page_note(&mut self) -> Result<(), SyncError> {
        if self.applying.remove(&self.state.domain).is_some() {
            self.journal.write(journal::APPLYING_FILE, &self.applying)?;
        }
        Ok(())
    }

    /// Whether a page of a domain this device still syncs may have written
    /// files the state file doesn't map yet.
    fn page_unfinished(&self) -> bool {
        self.applying.keys().any(|domain| {
            *domain == self.state.domain || self.state.restricted.contains_key(domain)
        })
    }

    /// Runs `apply` on the log a checked page moved to. The log stays there
    /// only when it succeeds: a failure leaves it where the cursor is, so
    /// the page comes back whole with its bytes, and the objects it already
    /// wrote keep their files.
    fn with_page_log<T>(
        &mut self,
        log: Log,
        apply: impl FnOnce(&mut Self) -> Result<T, SyncError>,
    ) -> Result<T, SyncError> {
        let before = std::mem::replace(&mut self.state.log, log);
        let result = apply(self);
        if result.is_err() {
            self.state.log = before;
        }
        result
    }

    /// Gives the objects an earlier page held back another try. One that
    /// fails again keeps waiting, since its bytes wait in the review store
    /// and no record of this page depends on it.
    fn retry_waiting(&mut self) -> Result<(), SyncError> {
        if self.matching {
            return Ok(());
        }
        for rid in self.unsettled() {
            // The rewrite settles an object a rewind found lagging.
            if !self.state.restore.rewrites.contains_key(&rid)
                && !self.awaits_bytes(&rid, &BTreeMap::new())
                && let Err(error) = self.settle(rid, &BTreeMap::new())
            {
                tracing::warn!(%error, "an object that waits for its file stays waiting");
            }
        }
        // A hold that ended leaves files to match with the domain's live
        // objects before anything writes there (§9).
        if self.rematch {
            self.match_local()?;
            self.rematch = false;
        }
        self.end_asides();
        Ok(())
    }

    /// Settles each fork the log holds (§14): once the accepted policy
    /// ends the forked device's write access to the domain at a change r,
    /// the device fetches checkpoints from the latest back through
    /// `previous` to the first whose `policy_revision` is at or above r,
    /// reads the log from its cursor through that checkpoint's
    /// `covered_seq`, and keeps the branch whose head the checkpoint lists.
    /// A fork it can't settle yet keeps holding the cursor.
    async fn settle_forks(&mut self, service: &mut SyncService) -> Result<(), SyncError> {
        let (workspace, domain) = (self.state.workspace, self.state.domain);
        for (device, at) in self.state.log.forked.clone() {
            let Some(remote) = self.remote.as_ref() else {
                return Ok(());
            };
            let policy = &remote.policy;
            if policy.head_snapshot().can_write(&device, &domain) {
                continue;
            }
            // The first change after the forked record's position that ends
            // the device's write access (§14).
            let head = policy.head().0;
            let Some(ended) = (at.max(1) + 1..=head).find(|&r| {
                policy
                    .at(r - 1)
                    .is_some_and(|s| s.can_write(&device, &domain))
                    && policy.at(r).is_some_and(|s| !s.can_write(&device, &domain))
            }) else {
                continue;
            };
            let Some(latest) = service.client().checkpoint(workspace, domain).await? else {
                continue;
            };
            let mut covering = latest.bundle;
            if covering.checkpoint.0.body.policy_revision < ended {
                continue;
            }
            loop {
                let previous = covering.checkpoint.0.body.previous;
                if previous.is_zero() {
                    break;
                }
                let Some(entry) = service
                    .client()
                    .checkpoint_by_digest(workspace, domain, previous)
                    .await?
                else {
                    return Err(SyncError::Check("sync_chain_gap"));
                };
                let EntryRecord::Checkpoint(before) = entry.record else {
                    return Err(SyncError::Check("sync_chain_gap"));
                };
                if before.checkpoint.0.digest() != previous {
                    return Err(SyncError::Check("sync_chain_gap"));
                }
                if before.checkpoint.0.body.policy_revision < ended {
                    break;
                }
                covering = before;
            }
            let Some(kept) = covering.heads.iter().find(|h| h.device == device).cloned() else {
                continue;
            };
            let covered = covering.checkpoint.0.body.covered_seq;
            let mut records = Vec::new();
            let mut after = self.state.log.cursor;
            while after < covered {
                let response = service
                    .client()
                    .pull(workspace, vec![PullCursor { domain, after }], 0)
                    .await?;
                let Some(page) = response.pages.0.into_iter().find(|p| p.domain == domain) else {
                    return Err(SyncError::Check("sync_chain_gap"));
                };
                if page.complete_through <= after {
                    break;
                }
                for entry in page.entries.iter().filter(|e| e.seq <= covered) {
                    if let EntryRecord::Operation(op) = &entry.record
                        && op.body.device == device
                    {
                        records.push(ChainRecord::from_operation(op, entry.seq));
                    }
                }
                after = page.complete_through;
            }
            if let Ok(reverted) = self.state.log.verifier.resolve_fork(&kept, &records) {
                self.revert(device, &reverted, &BTreeMap::new())?;
                self.state.log.forked.remove(&device);
                self.save()?;
            }
        }
        Ok(())
    }

    /// Takes out of the journal the records of `device` that a settled
    /// fork reverted (§14): each leaves the live set of its object, its
    /// state and the per-record refs the next checkpoint's heads come
    /// from, and each touched object's file follows its live set again.
    fn revert(
        &mut self,
        device: Id,
        reverted: &[sync_protocol::chain::Reverted],
        contents: &Bodies,
    ) -> Result<(), SyncError> {
        let mut touched = Vec::new();
        for record in reverted {
            let Some(rid) = self.state.log.live.remove_digest(&record.digest) else {
                continue;
            };
            let key = OpKey {
                device,
                counter: record.counter,
            };
            if let Some(object) = self.state.objects.get_mut(&rid)
                && object
                    .states
                    .get(&key)
                    .is_some_and(|s| s.digest == record.digest)
            {
                object.states.remove(&key);
            }
            self.state.unreadable.retain(|u| {
                !(u.rid == rid
                    && u.device == device
                    && u.counter == record.counter
                    && u.seq == record.seq)
            });
            self.state
                .log
                .checkpoints
                .since
                .retain(|r| r.op_digest != record.digest);
            if !touched.contains(&rid) {
                touched.push(rid);
            }
        }
        // The kept branch's records carry the device's policy revision and
        // generation again.
        if !reverted.is_empty() {
            self.state.log.last.remove(&device);
        }
        for rid in touched {
            self.settle(rid, contents)?;
        }
        Ok(())
    }

    /// Walks the server's manifest at `at` against the device's own to
    /// find the objects whose leaves differ (§17): the bucket hashes first,
    /// then the leaf refs of each bucket that differs. A server that can't
    /// serve the manifest leaves the list empty.
    async fn walk_manifest(
        &mut self,
        service: &mut SyncService,
        at: u64,
        own: &sync_protocol::manifest::Manifest,
    ) -> Vec<Id> {
        let (workspace, domain) = (self.state.workspace, self.state.domain);
        let Ok(theirs) = service
            .client()
            .manifest_buckets(workspace, domain, at)
            .await
        else {
            return Vec::new();
        };
        let mine = own.bucket_hashes();
        let mut differing = BTreeSet::new();
        for (index, (a, b)) in mine.iter().zip(theirs.buckets.iter()).enumerate() {
            if a == b {
                continue;
            }
            let index = index as u16;
            let mut leaves: BTreeMap<Id, Vec<sync_protocol::records::Ref>> = BTreeMap::new();
            let mut after = None;
            loop {
                let Ok(page) = service
                    .client()
                    .manifest_leaves(workspace, domain, at, index, after.as_ref())
                    .await
                else {
                    break;
                };
                for leaf in page.leaves.iter() {
                    leaves.entry(leaf.rid).or_default().push(leaf.op.clone());
                }
                match page.next {
                    Some(next) => after = Some(next),
                    None => break,
                }
            }
            let ours: BTreeMap<Id, Vec<sync_protocol::records::Ref>> =
                own.bucket_leaves(index).into_iter().collect();
            for rid in ours.keys().chain(leaves.keys()) {
                if ours.get(rid) != leaves.get(rid) {
                    differing.insert(*rid);
                }
            }
        }
        differing.into_iter().collect()
    }

    /// Fetches by digest the checkpoints a page's entries show the log
    /// left out (§17, Checkpoint chain): before a checkpoint entry whose
    /// `previous` isn't the last checkpoint reached, and before a record
    /// of the current generation that names a checkpoint the device hasn't
    /// reached, at or above the retention floor. Each walk follows
    /// `previous` back to the last checkpoint reached; one the server can't
    /// serve, or a walk that passes it, reports `sync_chain_gap`. Returns
    /// the fetched entries by the index of the entry they go before,
    /// oldest first.
    async fn fetch_hidden_checkpoints(
        &mut self,
        service: &mut SyncService,
        page: &Page,
    ) -> Result<BTreeMap<usize, Vec<Entry>>, SyncError> {
        use sync_protocol::manifest::{ChainLink, CheckpointWalk, WalkEntry};

        let checkpoints = &self.state.log.checkpoints;
        // A writer that lags names a checkpoint below the floor or below
        // the device's bootstrap point, which needs no check.
        let floor = self
            .state
            .log
            .retention_floor
            .max(page.retention_floor)
            .max(checkpoints.bootstrap_seq);
        let reached: Vec<(u64, Digest)> = checkpoints
            .reached
            .iter()
            .map(|(n, r)| (*n, r.digest))
            .collect();
        let entries: Vec<WalkEntry> = page
            .entries
            .iter()
            .map(|entry| match &entry.record {
                EntryRecord::Checkpoint(bundle) => {
                    WalkEntry::Checkpoint(ChainLink::of(&bundle.checkpoint.0))
                }
                EntryRecord::Operation(op) => WalkEntry::Operation {
                    generation: op.body.generation,
                    checkpoint_seq: op.body.checkpoint_seq,
                    checkpoint: op.body.checkpoint,
                },
                _ => WalkEntry::Other,
            })
            .collect();
        // The walk runs on what the server served so far, fetching each
        // checkpoint it misses and running again.
        let mut cache: BTreeMap<Digest, Option<Entry>> = BTreeMap::new();
        loop {
            let mut fetcher = CachedCheckpoints {
                cache: &cache,
                workspace: self.state.workspace,
                domain: self.state.domain,
                misses: Vec::new(),
            };
            let planned =
                CheckpointWalk::new(reached.iter().copied(), floor, self.state.generation)
                    .plan(&entries, &mut fetcher);
            let misses = std::mem::take(&mut fetcher.misses);
            if misses.is_empty() {
                let planned = planned.map_err(|_| SyncError::Check("sync_chain_gap"))?;
                return Ok(planned
                    .into_iter()
                    .map(|(index, walk)| {
                        let fetched = walk
                            .iter()
                            .filter_map(|link| cache.get(&link.digest).cloned().flatten())
                            .collect();
                        (index, fetched)
                    })
                    .collect());
            }
            for digest in misses {
                let fetched = service
                    .client()
                    .checkpoint_by_digest(self.state.workspace, self.state.domain, digest)
                    .await?;
                cache.insert(digest, fetched);
            }
        }
    }

    /// Checks a page's shape and its positions against what the server
    /// reported before in this generation (§14, §15).
    fn check_page(&mut self, page: &Page) -> Result<(), SyncError> {
        if page.restore_generation < self.state.generation {
            return Err(SyncError::Check("sync_server_rollback"));
        }
        // A restore: the device applies nothing from this page, and the
        // round's gate compares (§14).
        if page.restore_generation > self.state.generation {
            return Err(SyncError::Check("sync_restore_generation"));
        }
        let floored = matches!(page.status, PageStatus::Ok | PageStatus::Compacted);
        if (page.status == PageStatus::Ok
            && (page.head < self.state.log.cursor || page.head < self.state.log.head))
            || (floored && page.checkpoint_seq < self.state.log.checkpoint_seq)
        {
            return Err(SyncError::Check("sync_server_rollback"));
        }
        if floored && page.retention_floor < self.state.log.retention_floor {
            return Err(SyncError::Check("sync_manifest_rollback"));
        }
        if page.status == PageStatus::Compacted && page.after >= page.retention_floor {
            return Err(SyncError::Check("sync_manifest_rollback"));
        }
        page.check_shape()
            .map_err(|_| SyncError::Network("the pull page breaks §15".into()))
    }

    /// Judges every record of `page` on copies of the log's state; returns
    /// the checked page, or `None` when a record's key hasn't arrived.
    async fn judge_page(
        &mut self,
        service: &mut SyncService,
        page: &Page,
        extra: &BTreeMap<usize, Vec<Entry>>,
    ) -> Result<Option<Checked>, SyncError> {
        let mut cache: BTreeMap<(Id, u64), Fetched> = BTreeMap::new();
        for _ in 0..64 {
            let mut fetcher = Cached {
                cache: &cache,
                misses: Vec::new(),
                forked: None,
            };
            let outcome = self.judge_with(page, extra, &mut fetcher);
            let misses = std::mem::take(&mut fetcher.misses);
            if let (Err(SyncError::Check("sync_chain_forked")), Some((device, at))) =
                (&outcome, fetcher.forked)
                && misses.is_empty()
                && !self.state.log.forked.contains_key(&device)
            {
                self.state.log.forked.insert(device, at);
                self.save()?;
            }
            match outcome {
                Err(error) if !misses.is_empty() => {
                    let _ = error;
                    for (device, counter) in misses {
                        let fetched = match service
                            .client()
                            .chain_position(
                                self.state.workspace,
                                self.state.domain,
                                device,
                                counter,
                            )
                            .await
                        {
                            Ok(Some(entry)) => match &entry.record {
                                EntryRecord::Operation(op) => {
                                    Fetched::Record(ChainRecord::from_operation(op, entry.seq))
                                }
                                _ => Fetched::NotFound,
                            },
                            Ok(None) => Fetched::NotFound,
                            Err(SyncError::Refused { code, .. }) if code == "pruned" => {
                                Fetched::Pruned
                            }
                            Err(error) => return Err(error),
                        };
                        cache.insert((device, counter), fetched);
                    }
                }
                other => return other,
            }
        }
        Err(SyncError::Check("sync_chain_gap"))
    }

    fn judge_with(
        &self,
        page: &Page,
        extra: &BTreeMap<usize, Vec<Entry>>,
        fetcher: &mut Cached<'_>,
    ) -> Result<Option<Checked>, SyncError> {
        let remote = self
            .remote
            .as_ref()
            .ok_or(SyncError::Check("sync_workspace_unverified"))?;
        let policy = &remote.policy;
        let ended: BTreeMap<u64, Digest> = self
            .state
            .ended_epochs
            .iter()
            .map(|e| (e.body.epoch, e.digest()))
            .collect();
        let mut log = self.state.log.clone();
        for wanted in &mut log.wanted {
            if wanted.by == u64::MAX && self.armed.contains(&(wanted.epoch, wanted.number)) {
                wanted.by = page.head;
            }
        }
        let mut records = Vec::new();
        let mut walks = Vec::new();
        // The checkpoints fetched by digest go in before the entry that
        // named them, oldest first, as if the page had carried them (§17).
        let entries = page.entries.iter().enumerate().flat_map(|(i, entry)| {
            extra
                .get(&i)
                .into_iter()
                .flatten()
                .chain(std::iter::once(entry))
        });
        for entry in entries {
            match &entry.record {
                EntryRecord::Policy(policy_entry) => {
                    log.wanted
                        .retain(|w| w.epoch || w.number != policy_entry.revision);
                    let change = policy
                        .change(policy_entry.revision)
                        .ok_or(SyncError::Check("sync_policy_rollback"))?;
                    if change.digest() != policy_entry.head {
                        return Err(SyncError::Check("sync_policy_forked"));
                    }
                    log.judge
                        .policy_entry(policy_entry.revision, policy)
                        .map_err(|e| SyncError::Check(e.client_code()))?;
                    log.checkpoints
                        .note_policy_entry(entry.seq, policy_entry.revision);
                    if let (Some(before), Some(after)) = (
                        policy.at(policy_entry.revision - 1),
                        policy.at(policy_entry.revision),
                    ) {
                        log.note_write_access(
                            &self.state.domain,
                            policy_entry.revision,
                            entry.seq,
                            before,
                            after,
                        )?;
                    }
                    if matches!(change.body.kind, PolicyKind::CreateDomain { .. }) {
                        log.domain_entries.insert(policy_entry.revision, entry.seq);
                    }
                }
                EntryRecord::Epoch(epoch) => {
                    log.wanted
                        .retain(|w| !w.epoch || w.number != epoch.body.epoch);
                    log.epoch_entries = log.epoch_entries.max(epoch.body.epoch);
                    log.checkpoints
                        .note_epoch_entry(entry.seq, epoch.body.epoch, epoch.digest());
                    let accepted = remote
                        .epochs
                        .get(epoch.body.epoch)
                        .filter(|a| a.digest == epoch.digest());
                    let Some(accepted) = accepted else {
                        if remote.epochs.ended_at(epoch.body.epoch).is_some() {
                            // A replacement ended it; its records are judged
                            // as records under a skipped epoch, once the
                            // entry itself verifies (§9).
                            remote
                                .epochs
                                .check_ended_entry(epoch, &remote.policy)
                                .map_err(|e| SyncError::Check(e.client_code()))?;
                            log.judge.epoch_entry(&epoch.body);
                            log.skipped_rotators
                                .insert(epoch.body.epoch, epoch.body.rotating_device);
                            continue;
                        }
                        // The device accepted another record for this
                        // epoch: the server showed it one record and the
                        // log another (§30).
                        if remote.epochs.get(epoch.body.epoch).is_some() {
                            return Err(SyncError::Check("sync_key_mismatch"));
                        }
                        return Ok(None);
                    };
                    log.judge.epoch_entry(&accepted.record.body);
                }
                EntryRecord::Checkpoint(bundle) => {
                    let record = &bundle.checkpoint.0;
                    let previous = log
                        .checkpoints
                        .last_reached()
                        .map_or(0, |(_, r)| r.policy_revision);
                    if log.rewound {
                        log.check_final_heads(record.body.covered_seq, &bundle.heads, |device| {
                            policy.card_gone(device, previous)
                        })?;
                    }
                    // The checkpoint a client bootstrapped from, or one it
                    // fetched by digest, reaches it again (§17).
                    if log.checkpoints.has_reached(&record.digest()) {
                        // The pull that follows a bootstrap reaches the
                        // checkpoint's entry with every policy entry
                        // before it judged, so the signer's write access
                        // there gets its check by position again (§17).
                        let bootstrapped = log
                            .checkpoints
                            .accepted
                            .as_ref()
                            .is_some_and(|a| a.record.digest() == record.digest())
                            && log.checkpoints.bootstrap_seq == record.body.covered_seq;
                        if bootstrapped {
                            log.judge
                                .check_writer(
                                    &record.body.signer,
                                    record.body.policy_revision,
                                    policy,
                                )
                                .map_err(|e| SyncError::Check(e.client_code()))?;
                        }
                        continue;
                    }
                    let checked = if record.body.workspace != self.state.workspace
                        || record.body.domain != self.state.domain
                    {
                        Err("sync_manifest_mismatch")
                    } else {
                        log.checkpoints
                            .check(bundle, &log.live, &log.judge, policy, &remote.epochs)
                    };
                    match checked {
                        Ok(()) => {
                            log.checkpoints.accept(bundle, &mut log.live);
                            // Below an accepted checkpoint the verifier
                            // keeps only heads (§14).
                            log.verifier.forget_below(record.body.covered_seq);
                        }
                        Err(code) => {
                            tracing::warn!(
                                code,
                                number = record.body.number,
                                "a checkpoint failed its checks"
                            );
                            log.checkpoints.fail(record, code);
                            if code == "sync_manifest_mismatch" {
                                let own = log.checkpoints.own_manifest(bundle, &log.live);
                                if own.root() != record.body.manifest_root {
                                    walks.push((record.digest(), record.body.covered_seq, own));
                                }
                            }
                        }
                    }
                    log.checkpoints.reach(record, entry.seq);
                }
                EntryRecord::Operation(op) => {
                    log.check_final_record(
                        &op.body.device,
                        op.body.counter,
                        &op.digest(),
                        entry.seq,
                    )?;
                    match check_operation(
                        remote, &self.keys, &ended, &mut log, op, entry.seq, fetcher,
                    )? {
                        #[cfg(feature = "test-hooks")]
                        Judged::Record(mut record) if self.reads_like_0_4_8 => {
                            // Noura 0.4.8 knows no kind 5 (§13).
                            record.payload = record.payload.filter(|p| !p.kind.is_skill_file());
                            records.push(*record);
                        }
                        Judged::Record(record) => records.push(*record),
                        Judged::Ignored => {}
                        Judged::NoKey => return Ok(None),
                    }
                }
            }
        }
        // An entry the log owed by now, as for an accepted change or a
        // known epoch, is missing (§8, §9).
        if log.wanted.iter().any(|w| w.by <= page.complete_through) {
            return Err(SyncError::Check("sync_chain_gap"));
        }
        // The server acknowledged this device's records through a sequence
        // the page claims to cover, so they must be there (§14, Suffix
        // withholding).
        let own = self.credentials.keys.device();
        if let Some((counter, _, seq)) = self.state.own.acked
            && seq <= page.complete_through
            && log.verifier.head(&own).counter < counter
        {
            return Err(SyncError::Check("sync_chain_gap"));
        }
        Ok(Some(Checked {
            log,
            records,
            walks,
        }))
    }

    /// Applies a checked page: records each state in the journal, then
    /// brings each touched object's file in line with its live set.
    fn apply(&mut self, checked: Checked, fetched: Bodies) -> Result<usize, SyncError> {
        let Checked { log, records, .. } = checked;
        self.with_page_log(log, |sync| sync.apply_records(records, fetched))
    }

    fn apply_records(
        &mut self,
        records: Vec<CheckedRecord>,
        fetched: Bodies,
    ) -> Result<usize, SyncError> {
        let own = self.credentials.keys.device();
        if !records.is_empty() {
            self.authors_dirty = true;
        }
        let mut touched: Vec<Id> = Vec::new();
        let mut contents: Bodies = fetched;
        let mut applied = 0;
        let mut arrivals = Vec::new();
        let mut departures = Vec::new();
        let mut texts = text::TextPage::default();
        for record in records {
            let op = &record.op;
            let key = OpKey {
                device: op.body.device,
                counter: op.body.counter,
            };
            if let Some(payload) = record.payload.as_ref().filter(|p| is_text(p)) {
                let blob = text_blob(payload, &mut contents);
                if blob.is_none()
                    && lists_text_blob(payload)
                    && !texts.holds(&op.body.rid, &key)
                    && !self.text_holds(&op.body.rid, &key)
                {
                    continue;
                }
                self.take_text(&record, blob, &mut texts)?;
                let own = op.body.device == own;
                applied += usize::from(!own);
                continue;
            }
            let domain = self.active;
            let object = self.state.objects.entry(op.body.rid).or_default();
            object.domain = domain;
            if op.body.device == own {
                object.own_highest = object.own_highest.max(op.body.counter);
                // This device's own record: its file already holds it,
                // unless a lost journal forgot it.
                if let Some(state) = object.states.get_mut(&key) {
                    state.seq = Some(record.seq);
                    state.digest = op.digest();
                    state.epoch = op.body.epoch;
                    continue;
                }
            }
            applied += 1;
            match record.payload.as_ref().map(|p| &p.kind) {
                Some(PayloadKind::File {
                    origin: Some(origin),
                    ..
                }) => arrivals.push((op.body.rid, origin.clone())),
                Some(PayloadKind::Delete {
                    reason: DeleteReason::Moved,
                    target: Some(target),
                    ..
                }) => departures.push((op.body.rid, target.clone())),
                _ => {}
            }
            let content = match record.payload {
                Some(payload) => {
                    let content = carried(&payload, &mut contents, &self.blob_wrap);
                    #[cfg(feature = "test-hooks")]
                    let content = content.map(|c| as_recorded(c, self.leaves_copies));
                    content
                }
                None => {
                    let unreadable = state::Unreadable {
                        rid: op.body.rid,
                        device: op.body.device,
                        counter: op.body.counter,
                        seq: record.seq,
                    };
                    // A page that failed comes back with it.
                    if !self.state.unreadable.contains(&unreadable) {
                        self.state.unreadable.push(unreadable);
                    }
                    None
                }
            };
            if let Some(content) = &content
                && object.object_id.is_empty()
            {
                object.object_id = content.object_id.clone();
            }
            if record.class == OpClass::State {
                object.states.insert(
                    key,
                    StateInfo {
                        digest: op.digest(),
                        seq: Some(record.seq),
                        covers: op.body.supersedes.to_vec(),
                        content,
                        epoch: op.body.epoch,
                        policy_revision: op.body.policy_revision,
                    },
                );
            }
            if !touched.contains(&op.body.rid) {
                touched.push(op.body.rid);
            }
        }
        self.store_text_page(texts)?;
        // What this device wrote in an object that moved, and never sent,
        // comes back first: it went to the readers of the old place (§9).
        let moved = arrivals.iter().map(|(_, origin)| origin.rid);
        let new = self.new_where_all_left(&departures);
        for rid in moved.chain(departures.iter().map(|(rid, _)| *rid)) {
            self.take_back_before_move(rid)?;
        }
        for rid in new {
            self.take_records_back(rid)?;
            self.start_again(rid, true)?;
        }
        // A record stays unreadable only until something covers it (§13).
        for rid in &touched {
            let live: BTreeSet<OpKey> = self.live_ops(rid).into_iter().collect();
            self.state.unreadable.retain(|u| {
                u.rid != *rid
                    || live.contains(&OpKey {
                        device: u.device,
                        counter: u.counter,
                    })
            });
        }
        // A move's create comes before its delete: the new object takes
        // the file, and a delete whose create hasn't arrived waits (§9).
        for (moved, origin) in arrivals {
            self.arrive(moved, origin)?;
        }
        for (rid, target) in departures {
            if self.defers_delete(&target) {
                self.state.deferred_moves.insert(rid, target.rid);
                touched.retain(|t| *t != rid);
            } else {
                // The new object came first, and only the delete says what
                // the mover saw of your words.
                self.bring_late_words(target.rid, rid)?;
            }
        }
        // Every marker in the page stands as a root before any file beneath
        // it finds its place, and the marker's own file goes first (§9).
        self.update_roots()?;
        if self.matching {
            // The matching after a sync without the journal writes these.
            self.cache.extend(contents);
            return Ok(applied);
        }
        let markers = self.marker_objects();
        touched.sort_by_key(|rid| !markers.contains(rid));
        for rid in touched {
            if self.awaits_bytes(&rid, &contents) {
                continue;
            }
            self.settle(rid, &contents)?;
            // A state operation may have ended the note's lineage.
            self.note_text_change(rid);
        }
        self.settle_text()?;
        Ok(applied)
    }

    /// Fetches the blobs a checked page's records carry before the page
    /// applies (§18, §21). Each one streams into the journal's
    /// `downloads/` folder, where its segment hashes, `plaintext_length` and
    /// revision are checked before any file in the workspace changes. A
    /// file this device holds at the payload's revision lends its bytes
    /// instead: the object's own file is used where it is, and another
    /// object's file, such as the original of a copy, is copied into
    /// `downloads/` and hashed again as it is copied, else the blob
    /// downloads. A blob that fails a check fails the pull, and the cursor
    /// stays where it was.
    async fn fetch_blobs(
        &mut self,
        service: &mut SyncService,
        checked: &Checked,
    ) -> Result<Bodies, SyncError> {
        self.clear_downloads();
        let own = self.credentials.keys.device();
        let downloads = self.journal.downloads()?;
        let mut fetched = Bodies::new();
        let mut planned_text = Vec::new();
        let mut planned_files = Vec::new();
        let mut planned_bytes = 0u64;
        let mut seen_revisions = BTreeSet::new();
        for record in &checked.records {
            if let Some(Payload {
                kind:
                    PayloadKind::TextSnapshot {
                        content: Content::Blob(blob),
                        ..
                    }
                    | PayloadKind::TextUpdate {
                        content: Content::Blob(blob),
                        ..
                    },
                ..
            }) = &record.payload
            {
                let key = OpKey {
                    device: record.op.body.device,
                    counter: record.op.body.counter,
                };
                if record.op.body.device != own && !self.text_holds(&record.op.body.rid, &key) {
                    planned_bytes = planned_bytes.saturating_add(blob.ciphertext_length);
                    planned_text.push(blob.clone());
                }
                continue;
            }
            let Some(Payload {
                kind:
                    PayloadKind::File {
                        revision,
                        content: Content::Blob(blob),
                        ..
                    },
                ..
            }) = &record.payload
            else {
                continue;
            };
            let rid = record.op.body.rid;
            let key = OpKey {
                device: record.op.body.device,
                counter: record.op.body.counter,
            };
            let rewound = self.state.restore.journal.as_ref();
            let object = self
                .state
                .objects
                .get(&rid)
                .or_else(|| rewound?.get(&rid).map(|(object, _)| object));
            if key.device == own && object.is_some_and(|o| o.states.contains_key(&key)) {
                continue;
            }
            if fetched.contains_key(revision) || seen_revisions.contains(revision) {
                continue;
            }
            let holds = |local: &state::Local| {
                local.revision == *revision
                    && self.engine.hash_synced(&local.path).ok().flatten()
                        == Some(revision.to_hex())
            };
            if object.and_then(|o| o.local.as_ref()).is_some_and(holds) {
                continue;
            }
            let lent = self
                .state
                .objects
                .iter()
                .filter(|(other, _)| **other != rid)
                .filter_map(|(_, o)| o.local.as_ref())
                .filter(|local| local.revision == *revision)
                .find_map(|local| {
                    let copy = downloads.join(format!("{}.copy", revision.to_hex()));
                    copy_checked(&self.engine.sync_local_join(&local.path), &copy, revision)
                        .then_some(copy)
                });
            match lent {
                Some(path) => {
                    fetched.insert(*revision, Body::File(path));
                }
                None if self.may_arrive_later(&rid, blob) => continue,
                None => {
                    seen_revisions.insert(*revision);
                    planned_bytes = planned_bytes.saturating_add(blob.ciphertext_length);
                    planned_files.push((*revision, blob.clone()));
                }
            }
        }
        let total_planned = planned_text.len() + planned_files.len();
        if total_planned > 0 {
            self.progress
                .add_download_queue(total_planned, planned_bytes);
        }
        let workspace = self.state.workspace;
        let rewinding = self.state.restore.journal.is_some();
        for blob in &planned_text {
            let blob_id = blob.blob;
            let progress = &mut self.progress;
            let path = match service
                .client()
                .download_blob_progress(workspace, blob, None, &downloads, |offset, chunk| {
                    progress.note_download_blob_chunk(blob_id, offset, chunk);
                })
                .await
            {
                Ok(path) => path,
                Err(SyncError::Refused { code, .. }) if code == "blob_incomplete" && rewinding => {
                    continue;
                }
                Err(error) => return Err(error),
            };
            self.progress.note_download_file_done();
            fetched.insert(blob.ciphertext_digest, Body::File(path));
        }
        for (revision, blob) in &planned_files {
            let blob_id = blob.blob;
            let progress = &mut self.progress;
            let path = service
                .client()
                .download_blob_progress(
                    workspace,
                    blob,
                    Some(revision),
                    &downloads,
                    |offset, chunk| {
                        progress.note_download_blob_chunk(blob_id, offset, chunk);
                    },
                )
                .await?;
            self.progress.note_download_file_done();
            fetched.insert(*revision, Body::File(path));
        }
        Ok(fetched)
    }

    /// Removes the files in the journal's `downloads/` folder that no
    /// matching still waits for.
    fn clear_downloads(&self) {
        let downloads = self.journal.dir().join(journal::DOWNLOADS);
        let waiting: BTreeSet<&std::path::PathBuf> = self
            .cache
            .values()
            .filter_map(|body| match body {
                Body::File(path) => Some(path),
                Body::Bytes(_) => None,
            })
            .collect();
        let arriving: Vec<&Path> = self.arriving.files().collect();
        for entry in std::fs::read_dir(&downloads)
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = entry.path();
            if !waiting.contains(&path) && !arriving.contains(&path.as_path()) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    /// Lists the objects in conflict (§16).
    pub fn conflicts(&self) -> Vec<Conflict> {
        let mut conflicts = Vec::new();
        for (rid, object) in self.state.objects.iter() {
            // A file that waits for you asks one question at a time.
            if self.state.held.contains_key(rid) {
                continue;
            }
            let branches = self.branches(rid, object);
            let open = branches.iter().filter(|b| !self.answered(rid, &b.key));
            if branches.len() > 1 && open.count() > 1 {
                conflicts.push(Conflict {
                    rid: *rid,
                    branches,
                });
            }
        }
        conflicts
    }

    /// Whether an answer this device signed covers the state of `rid` at
    /// `key`. The state stays live until the log holds the answer, which
    /// the server may have taken already.
    fn answered(&self, rid: &Id, key: &OpKey) -> bool {
        let Some(object) = self.state.objects.get(rid) else {
            return false;
        };
        let covers = |state: &StateInfo| {
            let covers = &mut state.covers.iter();
            covers.any(|c| c.device == key.device && c.counter >= key.counter)
        };
        let waiting = self.state.outbox.iter().any(|outgoing| {
            let body = &outgoing.record.body;
            let signed = OpKey {
                device: body.device,
                counter: body.counter,
            };
            body.rid == *rid && !outgoing.rewrite && object.states.get(&signed).is_some_and(covers)
        });
        let own = self.credentials.keys.device();
        let cursor = self.log_of(object.domain).cursor;
        waiting
            || object.states.iter().any(|(signed, state)| {
                signed.device == own && state.seq.is_some_and(|seq| seq > cursor) && covers(state)
            })
    }

    /// The distinct live states of `rid`, one per state, lowest operation
    /// digest first, identical states folded together.
    fn branches(&self, rid: &Id, object: &Object) -> Vec<Branch> {
        let mut distinct: Vec<(Digest, Branch, Carried)> = Vec::new();
        for key in self.live_states(rid) {
            let Some(info) = object.states.get(&key) else {
                continue;
            };
            let Some(content) = &info.content else {
                continue;
            };
            if let Some(existing) = distinct.iter_mut().find(|(_, _, c)| same_state(c, content)) {
                if info.digest < existing.0 {
                    existing.0 = info.digest;
                    existing.1.key = key;
                    existing.1.device = key.device;
                }
                continue;
            }
            let on_disk = object.local.as_ref().is_some_and(|l| {
                !content.delete && l.path == content.path && l.revision == content.revision
            }) || (content.delete && object.local.is_none());
            distinct.push((
                info.digest,
                Branch {
                    device: key.device,
                    path: (!content.delete).then(|| content.path.clone()),
                    on_disk,
                    key,
                },
                content.clone(),
            ));
        }
        distinct.sort_by_key(|(digest, _, _)| *digest);
        distinct.into_iter().map(|(_, b, _)| b).collect()
    }

    /// Gives the note at `path` the history of `edits` edits by two people,
    /// all in a snapshot since, as after a long session.
    #[cfg(feature = "test-hooks")]
    pub fn age_for_testing(&mut self, path: &str, edits: u64) {
        let rid = self.rid_at(path).expect("a synced note");
        let live = &mut self.state.log.live;
        for number in 1..=edits {
            let device = |number| Id([0xe0 + (number % 2) as u8; 16]);
            let covers = if number < edits {
                Vec::new()
            } else {
                [0, 1]
                    .map(|n| Cover {
                        device: device(n),
                        counter: edits,
                    })
                    .to_vec()
            };
            live.apply(sync_protocol::live::LiveOp {
                rid,
                device: device(number),
                counter: number,
                seq: 1,
                digest: hash(&number.to_le_bytes()),
                delete: false,
                covers,
                weight: 512,
            });
        }
    }

    /// The text of a conflict's branch, when it's small and its bytes are on
    /// this device. A branch that deletes the file has none.
    pub(crate) fn branch_text(&self, rid: &Id, branch: &Branch) -> Option<String> {
        const MOST: u64 = 256 * 1024;
        let path = branch.path.as_ref()?;
        let bytes = if branch.on_disk {
            let (size, ..) = stat(&self.engine, path).ok()??;
            (size <= MOST).then(|| self.engine.read_synced(path).ok().flatten())??
        } else {
            match self.content_body(rid, &branch.key, &BTreeMap::new()).ok()? {
                Body::Bytes(bytes) => bytes,
                Body::File(path) => {
                    let size = std::fs::metadata(&path).ok()?.len();
                    (size <= MOST).then(|| std::fs::read(&path).ok())??
                }
            }
        };
        String::from_utf8(bytes).ok()
    }

    /// Resolves the conflict on `rid` with the branch at `chosen`: writes it
    /// to disk and signs a state operation that covers every branch (§16).
    /// The operation goes out in the next round.
    pub fn choose(&mut self, rid: Id, chosen: OpKey) -> Result<(), SyncError> {
        let object = self
            .state
            .objects
            .get(&rid)
            .ok_or_else(|| SyncError::Invalid("no such object".into()))?;
        let content = object
            .states
            .get(&chosen)
            .and_then(|s| s.content.clone())
            .ok_or_else(|| SyncError::Invalid("no such branch".into()))?;
        // A version of yours that never synced waits for its own answer,
        // and the branch would go over it.
        if self.state.held.contains_key(&rid) {
            return Err(SyncError::FileChanged);
        }
        // Another answer or a newer edit covered the version since the page
        // showed it, and it must not come back over that.
        if !self.live_states(&rid).contains(&chosen) || self.answered(&rid, &chosen) {
            return Err(SyncError::FileChanged);
        }
        // A choice in a text-mode note covers its patches too, which ends
        // the lineage.
        let text = self.in_text_mode(&rid);
        let view: BTreeSet<OpKey> = if text {
            self.live_ops(&rid).into_iter().collect()
        } else {
            self.live_states(&rid).into_iter().collect()
        };
        let covers = self.covers_of(&rid, &view);
        if content.delete {
            if let Some(local) = object.local.clone() {
                self.engine
                    .delete_synced(&local.path, &local.revision.to_hex())
                    .map_err(core)?;
            }
            self.state.objects.get_mut(&rid).expect("checked").local = None;
            let domain = self.object_domain(&rid);
            self.in_domain(domain, |sync| {
                sync.sign_delete(rid, covers, Gone::by_your_answer())
            })?;
        } else {
            // A text-mode branch's bytes come from its document.
            let merged = match content.text {
                Some(_) => self.text_body_of(&rid)?,
                None => None,
            };
            let (body, revision) = match merged {
                Some(bytes) => {
                    let revision = hash(&bytes);
                    (Body::Bytes(bytes), revision)
                }
                None => (
                    self.content_body(&rid, &chosen, &BTreeMap::new())?,
                    content.revision,
                ),
            };
            self.place(&rid, &content.path, &body, revision)?;
            let found = self.found_on_disk(&content.path)?;
            if found.revision != revision {
                return Err(SyncError::FileChanged);
            }
            let domain = self.object_domain(&rid);
            let Some(cleared) = self.clear(Some(rid), &found, domain)? else {
                return self.save();
            };
            self.in_domain(domain, |sync| sync.sign_file(rid, cleared, covers))?;
        }
        if text {
            self.end_text(rid)?;
        }
        self.save()
    }

    /// The file at `path`, as the walk would find it: its bytes when it's
    /// Markdown or fits inline, else only its revision, hashed as it
    /// streams.
    fn found_on_disk(&self, path: &str) -> Result<Found, SyncError> {
        let (size, modified_ns, file_id) = stat(&self.engine, path)
            .map_err(|error| SyncError::Invalid(error.to_string()))?
            .ok_or_else(|| SyncError::Invalid("the file went away".into()))?;
        let (revision, bytes) = read_for_sync(&self.engine, path, size)
            .ok_or_else(|| SyncError::Invalid("the file went away".into()))?;
        Ok(Found {
            file: local_core::SyncedFile {
                relative_path: path.to_owned(),
                size,
                modified_ns,
                file_id,
            },
            revision,
            object_id: bytes
                .as_deref()
                .map(|bytes| capture::object_id_of(path, bytes))
                .unwrap_or_default(),
            text_id: bytes
                .as_deref()
                .map(|bytes| capture::text_id_of(path, bytes))
                .unwrap_or_default(),
            bytes,
        })
    }
}

/// What sync needs of the file at `path`, whose size is `size`: its
/// revision, and its bytes when it's Markdown or fits inline. A larger file
/// is hashed as it streams, so an attachment never sits in memory.
pub(super) fn read_for_sync(
    engine: &WorkspaceEngine,
    path: &str,
    size: u64,
) -> Option<(Digest, Option<Vec<u8>>)> {
    if path.ends_with(".md") || capture::fits_inline(path, "", size) {
        let bytes = engine.read_synced(path).ok().flatten()?;
        Some((hash(&bytes), Some(bytes)))
    } else {
        let revision = engine.hash_synced(path).ok().flatten()?;
        Some((Digest::from_hex(&revision)?, None))
    }
}

/// A record that passed every check.
struct CheckedRecord {
    op: Signed<Operation>,
    seq: u64,
    class: OpClass,
    /// The payload, or `None` when the record didn't open.
    payload: Option<Payload>,
}

/// A page whose records all passed.
struct Checked {
    log: Log,
    records: Vec<CheckedRecord>,
    /// Checkpoints whose root differs from the device's own manifest at
    /// their `covered_seq`, which the device then walks (§17).
    walks: Vec<(Digest, u64, sync_protocol::manifest::Manifest)>,
}

/// Serves chain positions the device fetched, and notes the ones it
/// hasn't, which the next pass fetches.
/// The checkpoints a walk fetched so far, by digest, noting each one it
/// misses.
struct CachedCheckpoints<'a> {
    cache: &'a BTreeMap<Digest, Option<Entry>>,
    workspace: Id,
    domain: Id,
    misses: Vec<Digest>,
}

impl sync_protocol::manifest::CheckpointFetcher for CachedCheckpoints<'_> {
    fn checkpoint(&mut self, digest: &Digest) -> Option<sync_protocol::manifest::ChainLink> {
        let Some(fetched) = self.cache.get(digest) else {
            self.misses.push(*digest);
            return None;
        };
        let EntryRecord::Checkpoint(bundle) = &fetched.as_ref()?.record else {
            return None;
        };
        let record = &bundle.checkpoint.0;
        (record.body.workspace == self.workspace && record.body.domain == self.domain)
            .then(|| sync_protocol::manifest::ChainLink::of(record))
    }
}

struct Cached<'a> {
    cache: &'a BTreeMap<(Id, u64), Fetched>,
    misses: Vec<(Id, u64)>,
    /// The device whose record reported `sync_chain_forked`, with the
    /// revision of the latest policy entry before the record.
    forked: Option<(Id, u64)>,
}

impl ChainFetcher for Cached<'_> {
    fn fetch(&mut self, device: &Id, counter: u64) -> Fetched {
        match self.cache.get(&(*device, counter)) {
            Some(fetched) => *fetched,
            None => {
                self.misses.push((*device, counter));
                Fetched::NotFound
            }
        }
    }
}

/// What the checks of one operation found.
enum Judged {
    /// It passed, and the device applies it.
    Record(Box<CheckedRecord>),
    /// It repeats a position the device applied, or an earlier attempt.
    Ignored,
    /// The device doesn't hold the key of its epoch yet, which holds the
    /// cursor (§13).
    NoKey,
}

/// The client checks of §13 on one operation, before it decrypts it, then
/// its decryption.
fn check_operation(
    remote: &RemoteWorkspace,
    keys: &BTreeMap<u64, SecretKey>,
    ended: &BTreeMap<u64, Digest>,
    log: &mut Log,
    op: &Signed<Operation>,
    seq: u64,
    fetcher: &mut Cached<'_>,
) -> Result<Judged, SyncError> {
    let body = &op.body;
    // A record from another log: an honest server stores each record in the
    // domain it names (§13).
    if body.workspace != remote.workspace || body.domain != remote.domain {
        return Err(SyncError::Check("sync_chain_reordered"));
    }
    let policy = &remote.policy;
    let device = policy
        .at(body.policy_revision)
        .and_then(|snapshot| snapshot.devices.get(&body.device))
        .ok_or(SyncError::Check("sync_writer_not_authorized"))?;
    op.verify(&device.card.signing_public)
        .map_err(|_| SyncError::Check("sync_writer_not_authorized"))?;
    // The other branch of a settled fork: the client ignores it (§14).
    if log.verifier.ignores(&body.device, &op.digest()) {
        return Ok(Judged::Ignored);
    }
    let change = policy
        .change(body.policy_revision)
        .ok_or(SyncError::Check("sync_writer_not_authorized"))?;
    if change.digest() != body.policy_head {
        return Err(SyncError::Check("sync_policy_forked"));
    }
    if let Some((revision, generation)) = log.last.get(&body.device)
        && (body.policy_revision < *revision || body.generation < *generation)
    {
        return Err(SyncError::Check("sync_policy_regressed"));
    }
    log.judge
        .check_operation(&body.device, body.policy_revision, body.epoch, policy)
        .map_err(|e| SyncError::Check(e.client_code()))?;
    let verdict = log
        .verifier
        .process_one(&ChainRecord::from_operation(op, seq), fetcher)
        .map_err(|e| {
            if e == ChainError::Forked {
                fetcher.forked = Some((body.device, log.judge.latest_policy_entry().unwrap_or(0)));
            }
            SyncError::Check(e.client_code())
        })?;
    // The key of its epoch, from an envelope or a later key's lineage, or
    // an epoch this device accepted before a replacement ended it.
    let epoch_record = remote
        .epochs
        .get(body.epoch)
        .map(|e| e.digest)
        .or_else(|| ended.get(&body.epoch).copied());
    let opened = match (epoch_record, keys.get(&body.epoch)) {
        (Some(digest), Some(key)) => Some((digest, key)),
        _ => match remote.epochs.ended_at(body.epoch) {
            // An epoch a replacement skipped and this device never
            // accepted: its rotator's records, and those of a device that
            // lost read access by the replacement, count as unreadable; any
            // other is one an honest server refused (§9).
            Some(revision) => match judge_skipped_epoch_record(
                policy,
                &remote.domain,
                &body.device,
                log.skipped_rotators.get(&body.epoch),
                revision,
            ) {
                SkippedEpochRecord::Unreadable => None,
                SkippedEpochRecord::Hold => return Err(SyncError::Check("sync_key_mismatch")),
            },
            None => return Ok(Judged::NoKey),
        },
    };
    let live = LiveOp::from_operation(op, seq);
    if !matches!(verdict, ChainVerdict::Ignore) {
        log.checkpoints.note_record(live.as_ref());
    }
    let class = match verdict {
        ChainVerdict::Ignore => return Ok(Judged::Ignored),
        ChainVerdict::Replace { replaced } => {
            log.live.remove(&body.rid, &replaced);
            log.live.apply(live)
        }
        ChainVerdict::Accept => log.live.apply(live),
    };
    log.last
        .insert(body.device, (body.policy_revision, body.generation));
    // A record that passes every check but doesn't open counts as applied
    // and unreadable (§13).
    let payload = opened.and_then(|(digest, key)| op.body.open_payload(key, &digest, class).ok());
    Ok(Judged::Record(Box::new(CheckedRecord {
        op: op.clone(),
        seq,
        class,
        payload,
    })))
}

/// Copies the file at `from` to `to`, streaming, and reports whether its
/// bytes hashed to `revision`; a copy that doesn't is removed.
fn copy_checked(from: &Path, to: &Path, revision: &Digest) -> bool {
    let copied = (|| -> std::io::Result<bool> {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut reader = std::fs::File::open(from)?;
        let mut writer = std::io::BufWriter::new(std::fs::File::create(to)?);
        let mut hasher = blake3::Hasher::new();
        let mut buffer = vec![0u8; 1 << 16];
        loop {
            let n = std::io::Read::read(&mut reader, &mut buffer)?;
            if n == 0 {
                break;
            }
            hasher.update(&buffer[..n]);
            std::io::Write::write_all(&mut writer, &buffer[..n])?;
        }
        std::io::Write::flush(&mut writer)?;
        Ok(Digest(*hasher.finalize().as_bytes()) == *revision)
    })();
    if copied.as_ref().is_ok_and(|same| *same) {
        return true;
    }
    let _ = std::fs::remove_file(to);
    false
}

/// The blobs a payload references, which its operation lists (§21).
fn listed_blobs(payload: &Payload) -> Vec<Id> {
    match &payload.kind {
        PayloadKind::File {
            content: Content::Blob(blob),
            ..
        }
        | PayloadKind::TextSnapshot {
            content: Content::Blob(blob),
            ..
        }
        | PayloadKind::TextUpdate {
            content: Content::Blob(blob),
            ..
        } => vec![blob.blob],
        _ => Vec::new(),
    }
}

/// Whether a payload belongs to text mode (§22).
fn is_text(payload: &Payload) -> bool {
    matches!(
        payload.kind,
        PayloadKind::TextSnapshot { .. } | PayloadKind::TextUpdate { .. }
    )
}

/// The file of the blob a text record's payload names, from the page's
/// downloads.
/// Whether a text record's bytes travel in a blob.
fn lists_text_blob(payload: &Payload) -> bool {
    matches!(
        &payload.kind,
        PayloadKind::TextSnapshot {
            content: Content::Blob(_),
            ..
        } | PayloadKind::TextUpdate {
            content: Content::Blob(_),
            ..
        }
    )
}

fn text_blob(payload: &Payload, contents: &mut Bodies) -> Option<Vec<u8>> {
    let blob = match &payload.kind {
        PayloadKind::TextSnapshot {
            content: Content::Blob(blob),
            ..
        }
        | PayloadKind::TextUpdate {
            content: Content::Blob(blob),
            ..
        } => blob,
        _ => return None,
    };
    match contents.remove(&blob.ciphertext_digest)? {
        Body::Bytes(bytes) => Some(bytes),
        Body::File(path) => std::fs::read(path).ok(),
    }
}

/// `content` as the version under test journals it: 0.7.1 dropped a delete's
/// target.
#[cfg(feature = "test-hooks")]
fn as_recorded(content: Carried, by_0_7_1: bool) -> Carried {
    if !by_0_7_1 {
        return content;
    }
    Carried {
        moved: None,
        told: false,
        ..content
    }
}

/// What a payload carries, keeping a file's bytes in `contents` by the
/// revision they hash to.
fn carried(payload: &Payload, contents: &mut Bodies, wrap: &SecretKey) -> Option<Carried> {
    match &payload.kind {
        PayloadKind::File {
            object_id,
            path,
            revision,
            content: Content::Inline { bytes },
            ..
        } => {
            if hash(&bytes.0) != *revision {
                return None;
            }
            contents.insert(*revision, Body::Bytes(bytes.0.clone()));
            Some(Carried {
                path: path.as_str().to_owned(),
                revision: *revision,
                delete: false,
                object_id: object_id.0.clone(),
                kept: None,
                blob: None,
                text: None,
                moved: None,
                told: false,
            })
        }
        PayloadKind::Delete {
            object_id,
            revision,
            target,
            ..
        } => Some(Carried {
            path: String::new(),
            revision: *revision,
            delete: true,
            object_id: object_id.0.clone(),
            kept: None,
            blob: None,
            text: None,
            moved: target.as_ref().map(|target| target.rid),
            told: true,
        }),
        PayloadKind::File {
            object_id,
            path,
            revision,
            content: Content::Blob(blob),
            ..
        } => Some(Carried {
            path: path.as_str().to_owned(),
            revision: *revision,
            delete: false,
            object_id: object_id.0.clone(),
            kept: None,
            blob: KeptBlob::wrap(blob, wrap),
            text: None,
            moved: None,
            told: false,
        }),
        // Text records go through `take_text`.
        _ => None,
    }
}

/// Whether two states are the same: both deletes, or the same decrypted
/// path and revision (§16).
pub(crate) fn same_state(a: &Carried, b: &Carried) -> bool {
    (a.delete && b.delete)
        || (!a.delete && !b.delete && a.path == b.path && a.revision == b.revision)
        || (a.text.is_some() && a.text == b.text)
}

fn policy_changes(policy: &PolicyChain) -> Vec<Signed<sync_protocol::records::PolicyChange>> {
    (1..=policy.head().0)
        .filter_map(|revision| policy.change(revision).cloned())
        .collect()
}

/// A file's size, modification time and file ID, as the listing reports
/// them, or `None` when no file is there. A file the system won't tell
/// about is an error, which says nothing about whether it's there.
#[allow(clippy::type_complexity)]
fn stat(
    engine: &WorkspaceEngine,
    path: &str,
) -> Result<Option<(u64, i64, Option<u64>)>, std::io::Error> {
    #[cfg(feature = "test-hooks")]
    if engine.gives_no_answer(path) {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    let path = engine.sync_local_join(path);
    let metadata = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(_) if engine.is_gone(&path) => return Ok(None),
        Err(error) => return Err(error),
    };
    let modified = metadata
        .modified()
        .ok()
        .and_then(|value| value.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|value| value.as_nanos().min(i64::MAX as u128) as i64)
        .unwrap_or(0);
    let id = engine.file_id(&path, &metadata);
    Ok(Some((metadata.len(), modified, id)))
}

/// The name in the workspace's latest profile, checked as §25 says, with
/// its revision and digest.
async fn profile_of(
    service: &mut SyncService,
    remote: &mut RemoteWorkspace,
) -> Result<(String, Option<ProfileMark>), SyncError> {
    let list = service.client().workspaces().await?;
    let profile = list
        .workspaces
        .0
        .into_iter()
        .find(|w| w.workspace == remote.workspace)
        .and_then(|w| w.profile)
        .map(|p| p.0)
        .ok_or_else(|| SyncError::Invalid("the workspace has no profile".into()))?;
    service.older_epochs(remote, profile.body.epoch).await?;
    let remote = &*remote;
    // A change took the profile's signer out of the workspace, as a
    // recovery does to the lost devices: an owner or admin device reads its
    // name and signs it again on its first round (§25).
    let snapshot = remote.policy.head_snapshot();
    let device = service.credentials().keys.device();
    let may_rename = snapshot
        .account_of(&device)
        .and_then(|account| snapshot.role(&account))
        .is_some_and(|role| matches!(role, Role::Owner | Role::Admin));
    if may_rename && !snapshot.is_device(&profile.body.signer) {
        let name = check_profile_from(remote, &profile, None, false)?;
        return Ok((name, None));
    }
    let name = check_profile(remote, &profile, None)?;
    Ok((name, Some(mark_of(&profile))))
}

fn mark_of(profile: &Signed<Profile>) -> ProfileMark {
    ProfileMark {
        revision: profile.body.profile_revision,
        digest: profile.digest(),
        policy_revision: profile.body.policy_revision,
        signer: profile.body.signer,
        epoch: profile.body.epoch,
    }
}

/// Checks a profile (§25) against the verified policy and the last one the
/// device accepted, and returns its name.
pub(crate) fn check_profile(
    remote: &RemoteWorkspace,
    profile: &Signed<Profile>,
    accepted: Option<&ProfileMark>,
) -> Result<String, SyncError> {
    check_profile_from(remote, profile, accepted, true)
}

/// [`check_profile`], leaving out, when `current_signer` is false, the
/// rule that no later change took its signer out of the workspace: the
/// device that signs a removed signer's profile again reads its name.
fn check_profile_from(
    remote: &RemoteWorkspace,
    profile: &Signed<Profile>,
    accepted: Option<&ProfileMark>,
    current_signer: bool,
) -> Result<String, SyncError> {
    let body = &profile.body;
    let policy = &remote.policy;
    if let Some(accepted) = accepted
        && (body.profile_revision < accepted.revision
            || (body.profile_revision == accepted.revision && profile.digest() != accepted.digest)
            || body.policy_revision < accepted.policy_revision)
    {
        return Err(SyncError::Check("sync_profile_rollback"));
    }
    let snapshot = policy
        .at(body.policy_revision)
        .ok_or(SyncError::Check("sync_policy_rollback"))?;
    if snapshot.digest != body.policy_head {
        return Err(SyncError::Check("sync_policy_forked"));
    }
    let signer = snapshot
        .devices
        .get(&body.signer)
        .ok_or(SyncError::Check("sync_writer_not_authorized"))?;
    let admin = snapshot
        .account_of(&body.signer)
        .and_then(|account| snapshot.role(&account))
        .is_some_and(|role| matches!(role, Role::Owner | Role::Admin));
    if !admin {
        return Err(SyncError::Check("sync_writer_not_authorized"));
    }
    profile
        .verify(&signer.card.signing_public)
        .map_err(|_| SyncError::Check("sync_writer_not_authorized"))?;
    // No change above its revision takes its signer out of the workspace.
    let (head, _) = policy.head();
    for revision in body.policy_revision + 1..=head {
        if current_signer
            && !policy
                .at(revision)
                .is_some_and(|s| s.is_device(&body.signer))
        {
            return Err(SyncError::Check("sync_writer_not_authorized"));
        }
    }
    // Its epoch passes the writer rule: no change at or below its revision
    // requires the workspace domain to rotate past it.
    let epoch = remote
        .epochs
        .get(body.epoch)
        .ok_or(SyncError::Check("sync_key_mismatch"))?;
    if policy
        .rotation_required(
            &remote.domain,
            epoch.record.body.policy_revision,
            body.policy_revision,
        )
        .is_some()
    {
        return Err(SyncError::Check("sync_epoch_stale"));
    }
    let key = remote
        .keys
        .get(&body.epoch)
        .ok_or(SyncError::Check("sync_key_mismatch"))?;
    let payload: ProfilePayload = body
        .open_payload(key, &epoch.digest)
        .map_err(|_| SyncError::Check("sync_record_unreadable"))?;
    Ok(payload.name.0)
}

impl RemoteWorkspace {
    /// The accepted epoch records, oldest first.
    pub(crate) fn epochs_oldest_first(&self) -> Vec<&Signed<sync_protocol::records::Epoch>> {
        (1..=self.epochs.latest().map_or(0, |e| e.record.body.epoch))
            .filter_map(|epoch| self.epochs.get(epoch).map(|e| &e.record))
            .collect()
    }
}

/// The workspaces your account syncs, by the names their encrypted
/// profiles carry (§25), for a second computer to pick from.
pub async fn synced_workspaces(service: &mut SyncService) -> Result<Vec<(Id, String)>, SyncError> {
    let list = service.client().workspaces().await?;
    let mut named = Vec::new();
    for info in list.workspaces.0 {
        // Nothing judges a chain here until its folder has compared (§14).
        if service.workspace_held(info.workspace) {
            continue;
        }
        let Ok(remote) = service.open_workspace(info.workspace).await else {
            continue;
        };
        let Some(profile) = info.profile.map(|p| p.0) else {
            continue;
        };
        if let Ok(name) = check_profile(&remote, &profile, None) {
            named.push((info.workspace, name));
        }
    }
    Ok(named)
}

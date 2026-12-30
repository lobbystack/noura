//! The open workspace's sync rounds, which the account backend's thread
//! runs with the account's sync service (docs/workspace-format/sync-v2.md
//! §15): it opens the folder's journal when a workspace opens, runs one
//! round each tick unless you paused sync, and keeps the Workspace sync
//! section's state in step.
//!
//! The rounds share the account's one service, so the device keeps one
//! view of its account chains. When the driver has nothing else to poll,
//! the folder follows the workspace's realtime channel (§23): it applies
//! the records frames that follow on from its cursor, pulls on a gap or a
//! notify and once a minute, and while the channel is down each round's
//! pull waits up to [`PULL_WAIT_SECONDS`] for new records. A change in
//! the workspace's files or something you do ends the wait, so local
//! changes go out at once (§15), and the wait lasts no longer than a note
//! that couldn't enter text mode takes to ask again (§22).
//!
//! [`PULL_WAIT_SECONDS`]: crate::sync::workspace::PULL_WAIT_SECONDS

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use local_core::WorkspaceEngine;

use crate::folder_sync::{
    ArchivedEntry, BranchEntry, ConflictEntry, FolderSyncAction, FolderSyncPhase, FolderSyncScreen,
    HeldEntry, HeldRootEntry, StoppedNoteEntry,
};
use crate::sync::realtime::Live;
use crate::sync::registry::Registry;
use crate::sync::workspace::text::{TextReview, TextReviewKind};
use crate::sync::workspace::{MoveReview, ProgressSink, WorkspaceSync};
use crate::sync::{Secrets, SyncError, SyncService};

/// How often the edits of open notes reach the disk while the server can't
/// be reached, as often as they go out otherwise.
const OFFLINE_TICK: std::time::Duration = std::time::Duration::from_millis(500);
/// How long attachments transfer before typing gets a turn while notes are open.
const INTERACTIVE_UPLOAD_TURN: std::time::Duration = std::time::Duration::from_secs(1);
/// How long attachments transfer per turn while the app is idle.
const BULK_UPLOAD_TURN: std::time::Duration = std::time::Duration::from_secs(15);
/// How many text review lines Settings lists.
const TEXT_REVIEW_LINES: usize = 32;
/// What Settings says after a device reports `sync_text_conflict`.
const TEXT_CONFLICT: &str =
    "Noura rebuilt a note a collaborator's version disagreed with. Check it below.";

/// What Settings says while a restricted folder waits for a new key.
const KEY_STOP: &str =
    "A restricted folder waits for another device to send its key. Everything else syncs.";

/// One line of Settings for a text review entry, unless the note has its
/// own entry with a choice.
fn text_review_line(sync: &WorkspaceSync, review: &TextReview) -> Option<String> {
    let path = sync
        .local_path(&review.rid)
        .unwrap_or_else(|| "A note".into());
    let device = review.signer.as_ref().map_or_else(
        || "another device".into(),
        |d| format!("device {}", short(d)),
    );
    Some(match review.kind {
        TextReviewKind::Unreadable => {
            format!(
                "{path}: this computer couldn't read an edit from {device}, so it left the edit out."
            )
        }
        TextReviewKind::Refused => format!(
            "{path}: this computer left out an edit from {device}, because it would land in different places on different computers."
        ),
        TextReviewKind::Disagrees => format!(
            "{path}: a version from {device} disagreed with this computer's records, and Noura rebuilt the note."
        ),
        TextReviewKind::Pending => {
            format!("{path}: some edits wait for an earlier edit this computer couldn't read.")
        }
        TextReviewKind::EndedLineage => format!(
            "{path}: an edit from {device} arrived after the note started over, so Noura didn't merge it."
        ),
        TextReviewKind::Stopped | TextReviewKind::OutsideRoot => return None,
    })
}

/// The review entries of text-mode notes, within what Settings lists.
fn text_review_lines(sync: &WorkspaceSync) -> Vec<String> {
    let mut lines: Vec<String> = sync
        .text_reviews()
        .iter()
        .filter_map(|review| text_review_line(sync, review))
        .collect();
    let more = lines.len().saturating_sub(TEXT_REVIEW_LINES);
    if more > 0 {
        lines.truncate(TEXT_REVIEW_LINES);
        lines.push(format!("And {more} more."));
    }
    lines
}

/// The pause between rounds while the server can't be reached. An open
/// note runs the thread every 50 ms, which without this would be a new
/// connection each time.
#[derive(Default)]
struct Unreached {
    failures: u32,
    until: Option<std::time::Instant>,
    ticked: Option<std::time::Instant>,
}

impl Unreached {
    /// A round failed for its connection: the next one waits 1 second, then
    /// 2, then 4.
    fn failed(&mut self) {
        let wait = std::time::Duration::from_secs(1 << self.failures.min(2));
        self.failures += 1;
        self.until = Some(std::time::Instant::now() + wait);
    }

    fn resting(&self) -> bool {
        self.until
            .is_some_and(|until| std::time::Instant::now() < until)
    }

    /// Whether the notes' tick is due during the pause.
    fn tick_due(&mut self) -> bool {
        let due = self.ticked.is_none_or(|at| at.elapsed() >= OFFLINE_TICK);
        if due {
            self.ticked = Some(std::time::Instant::now());
        }
        due
    }
}

/// What a quit asks about the notes open in their documents.
#[derive(Default)]
pub(super) struct OpenNotes {
    /// Whether there are any.
    pub(super) any: AtomicBool,
    /// Whether the round follows the realtime channel meanwhile, so it ends
    /// at the notes' next tick.
    pub(super) ticking: AtomicBool,
}

impl OpenNotes {
    fn set(&self, any: bool, connected: bool) {
        self.any.store(any, Ordering::SeqCst);
        self.ticking.store(any && connected, Ordering::SeqCst);
    }
}

/// How many lines of a version a conflict shows, and how much of each.
const ONLY_LINES: usize = 3;
const ONLY_CHARS: usize = 80;

/// The first lines of the version at `index` that no other version has.
/// None when a version isn't text here, since any line could then differ.
fn only_in(texts: &[Option<String>], index: usize) -> Vec<String> {
    let mut others = std::collections::BTreeSet::new();
    for (other, text) in texts.iter().enumerate() {
        let Some(text) = text else {
            return Vec::new();
        };
        if other != index {
            others.extend(text.lines().map(str::trim));
        }
    }
    let lines = texts[index].iter().flat_map(|text| text.lines());
    lines
        .map(str::trim)
        .filter(|line| !line.is_empty() && !others.contains(line))
        .take(ONLY_LINES)
        .map(|line| match line.char_indices().nth(ONLY_CHARS) {
            Some((end, _)) => format!("{}…", &line[..end]),
            None => line.to_owned(),
        })
        .collect()
}

/// The versions of a conflict, each by whose it is.
fn branch_entries(
    sync: &WorkspaceSync,
    rid: &sync_protocol::types::Id,
    branches: &[crate::sync::workspace::Branch],
) -> Vec<BranchEntry> {
    let texts: Vec<Option<String>> = branches
        .iter()
        .map(|branch| sync.branch_text(rid, branch))
        .collect();
    let own = sync.device();
    let yours = sync.account_of_device(&own);
    let others = branches
        .iter()
        .filter(|branch| branch.path.is_some() && branch.device != own);
    let alone = others.count() == 1;
    let elsewhere = branches.iter().filter(|b| b.device != own).count();
    branches
        .iter()
        .enumerate()
        .map(|(index, branch)| {
            let account = sync.account_of_device(&branch.device);
            let name = account.and_then(|account| sync.name_of(&account));
            let alone = if branch.path.is_some() {
                alone
            } else {
                elsewhere == 1
            };
            let (name, label) = match name {
                _ if branch.device == own => (
                    "This computer".to_owned(),
                    "Keep this computer's version".to_owned(),
                ),
                _ if alone && account.is_some() && account == yours => (
                    "Your other device".to_owned(),
                    "Keep your other device's version".to_owned(),
                ),
                Some(name) if account != yours => {
                    (name.to_owned(), format!("Keep {name}'s version"))
                }
                _ if alone && account.is_some() => (
                    "The other person".to_owned(),
                    "Keep the other person's version".to_owned(),
                ),
                _ => {
                    let device = short(&branch.device);
                    let label = format!("Keep the version from device {device}");
                    (format!("Device {device}"), label)
                }
            };
            let deletes = branch.path.is_none();
            BranchEntry {
                name,
                label: if deletes {
                    "Delete the file".to_owned()
                } else {
                    label
                },
                deletes,
                only: only_in(&texts, index),
                key: branch.key,
            }
        })
        .collect()
}

/// The open workspace and its sync.
#[derive(Default)]
pub(super) struct Folder {
    /// You asked to reset your devices from the restore notice.
    reset_wanted: bool,
    /// This folder's workspace has yet to accept a reset, so it stays out
    /// of sync until then.
    reset_held: bool,
    engine: Option<Arc<WorkspaceEngine>>,
    /// The workspace's reports since the folder attached. A report that
    /// lands between rounds, such as your save while the sync thread
    /// answers the editor, waits here and ends the next round's wait.
    heard: Option<tokio::sync::broadcast::Receiver<local_core::CoreEvent>>,
    sync: Option<WorkspaceSync>,
    /// The folder went away and came back, and no sync opened there since.
    came_back: bool,
    /// For a quit that waits for [`Self::save_typing`].
    open_notes: Arc<OpenNotes>,
    /// Notes whose documents stopped, for the next round to tell their
    /// windows.
    freed: Vec<crate::sync::workspace::text::LeftNote>,
    last_error: Option<String>,
    /// What a failed action in Settings > Sync reported, kept across healthy
    /// background rounds until the next action or folder change.
    action_error: Option<String>,
    /// What a note's records reported, until its review entry goes.
    text_problem: Option<String>,
    /// The folder lost or refused its journal, so it syncs again from the
    /// server and matches its files at the next round (§15).
    rebuild: bool,
    /// The folder's journal holds another replica ID: it waits for you to
    /// connect it.
    not_connected: bool,
    /// The server lost the account this folder synced under, with the
    /// device this computer held there (§14).
    account_lost: Option<sync_protocol::types::Id>,
    /// The workspace's realtime channel and its pull schedule.
    live: Live,
    /// Whether the last round followed the channel, and could again.
    followed: bool,
    /// The pause between rounds while the server can't be reached.
    unreached: Unreached,
    /// A round met the server's `unauthorized`, which the backend answers.
    session_ended: bool,
    /// The workspaces of your account that this computer doesn't keep.
    on_account: Vec<(sync_protocol::types::Id, String)>,
    /// The invited people who wait for this computer to approve them.
    invited_waiting: usize,
    /// The new devices of your account that wait for approval.
    devices_waiting: usize,
    /// Whether the folder's registry entry marks its synced copy deleted.
    deleted: bool,
    /// Whether the folder's registry entry remembers an owner account.
    owner_cached: bool,
    /// Whether the folder has a registry entry.
    has_entry: bool,
    /// The server refused this account as the workspace's owner.
    owner_denied: bool,
    /// Receives live sync progress updates during rounds.
    progress_sink: Option<ProgressSink>,
    /// Raised when interactive work wants an in-flight bulk transfer to yield.
    yield_transfer: Option<Arc<AtomicBool>>,
}

/// What a failed round or action tells you in the Workspace sync section.
fn folder_message(error: &SyncError) -> String {
    tracing::warn!(kind = ?error.code(), "a sync action failed");
    match error {
        SyncError::Network(_) => "The sync server can't be reached.".into(),
        SyncError::Check("sync_reseal_limit") => {
            "The server keeps refusing a change, so sending stopped.".into()
        }
        SyncError::Check("sync_journal_rollback") => {
            "This folder's sync records are out of date, so sync stopped.".into()
        }
        SyncError::Check("sync_folder_not_connected") => {
            "This folder copies a synced folder. Turn on sync to connect it.".into()
        }
        other => crate::account::problem_text(other),
    }
}

/// What the Sync section says when deleting the synced copy fails.
fn delete_message(error: &SyncError) -> String {
    match error {
        SyncError::Network(_) => {
            "Can't reach the sync server. Your synced copy wasn't deleted.".into()
        }
        SyncError::Refused { code, status, .. } if code == "internal" || *status >= 500 => {
            "Can't reach the sync server. Your synced copy wasn't deleted.".into()
        }
        SyncError::Refused { code, .. } if code == "forbidden" => {
            "Only the workspace's owner can delete its synced copy.".into()
        }
        other => folder_message(other),
    }
}

/// What the window says about the approvals that wait for you (§10).
fn approvals_attention(invited: usize, devices: usize) -> Option<String> {
    match (invited, devices) {
        (0, 0) => None,
        (0, 1) => Some("A new device waits for approval in Settings > Account.".into()),
        (0, _) => Some("New devices wait for approval in Settings > Account.".into()),
        (1, _) => Some("Someone you invited waits for approval in Settings > Sync.".into()),
        _ => Some("People you invited wait for approval in Settings > Sync.".into()),
    }
}

/// The files and folders that wait before more people can read them (§9). A
/// held file that only differs from its synced version isn't one of them.
fn waiting(moves: &[MoveReview], roots: &[HeldRootEntry], held: &[HeldEntry]) -> BTreeSet<String> {
    let moves = moves.iter().map(|review| review.rid.to_hex());
    let roots = roots.iter().map(|root| root.folder.clone());
    let held = held.iter().filter(|held| held.copy);
    moves
        .chain(roots)
        .chain(held.map(|held| held.rid.to_hex()))
        .collect()
}

/// What the window says about `waiting` moves and held folders, and about
/// `moved_in` files whose earlier versions stayed behind (§9).
fn attention(waiting: usize, moved_in: usize) -> Option<String> {
    match (waiting, moved_in) {
        (0, 0) => None,
        (0, _) => Some(
            "Earlier versions of a file you restricted stay in its old folder. See Settings > Sync.".into(),
        ),
        _ => Some(
            "Files wait for you in Settings > Sync before more people can read them.".into(),
        ),
    }
}

/// Whether two workspace names read as one to you.
fn same_name(left: &str, right: &str) -> bool {
    left.trim().to_lowercase() == right.trim().to_lowercase()
}

fn short(id: &sync_protocol::types::Id) -> String {
    id.to_hex().chars().take(8).collect()
}

impl Folder {
    /// The section's state now.
    pub(super) fn screen(&self, signed_in: bool, reaching: bool) -> FolderSyncScreen {
        if self.engine.is_none() {
            return FolderSyncScreen::default();
        }
        let mut screen = match &self.sync {
            Some(sync) => {
                let mut screen = FolderSyncScreen::of(&sync.status(), sync.paused());
                screen.conflicts = sync
                    .conflicts()
                    .into_iter()
                    .map(|conflict| ConflictEntry {
                        rid: conflict.rid,
                        path: sync.local_path(&conflict.rid).unwrap_or_default(),
                        branches: branch_entries(sync, &conflict.rid, &conflict.branches),
                    })
                    .collect();
                screen.stopped_notes =
                    sync.stopped_notes()
                        .into_iter()
                        .map(|(rid, path)| StoppedNoteEntry {
                            rid,
                            path,
                            outside: false,
                        })
                        .chain(sync.outside_notes().into_iter().map(|(rid, path)| {
                            StoppedNoteEntry {
                                rid,
                                path,
                                outside: true,
                            }
                        }))
                        .collect();
                screen.text_reviews = text_review_lines(sync);
                screen.held = sync
                    .held()
                    .into_iter()
                    .map(|(rid, path)| HeldEntry {
                        rid,
                        path,
                        copy: sync.held_copy_of_moved(&rid),
                        shown: sync.held_shown(&rid),
                    })
                    .collect();
                screen.chats_here = sync.chats_here();
                screen.held_roots = sync
                    .held_roots()
                    .into_iter()
                    .map(|(folder, files, people)| HeldRootEntry {
                        restore: sync.restorable_domain(&folder),
                        folder,
                        files,
                        people,
                    })
                    .collect();
                screen.unreadable = sync
                    .unreadable()
                    .into_iter()
                    .map(|(rid, device, _)| {
                        let path = sync.local_path(&rid).unwrap_or_else(|| "A file".into());
                        format!(
                            "{path}: a version from device {} couldn't be read, so this computer keeps the last version that could.",
                            short(&device)
                        )
                    })
                    .collect();
                screen.removal_hold = sync.removal_hold();
                screen.removal_over_limit = sync.removal_over_limit();
                let held: Vec<HeldEntry> = screen
                    .held
                    .iter()
                    .filter(|held| !sync.held_for_a_run(&held.rid))
                    .cloned()
                    .collect();
                screen.waiting = waiting(sync.moves_for_review(), &screen.held_roots, &held);
                screen.attention = attention(screen.waiting.len(), sync.moved_in().len());
                screen.deleted_away = sync.deleted_away();
                screen.archived = sync
                    .archived()
                    .iter()
                    .enumerate()
                    .map(|(index, a)| ArchivedEntry {
                        index,
                        path: a.path.clone(),
                    })
                    .collect();
                screen.can_delete_remote = screen.can_set_up_again && !self.owner_denied;
                screen
            }
            None if signed_in && self.account_lost.is_some() => FolderSyncScreen {
                phase: FolderSyncPhase::AccountLost,
                restore: Some(crate::folder_sync::lost_notice(
                    &crate::sync::workspace::restore::Lost::Server,
                    false,
                )),
                ..FolderSyncScreen::default()
            },
            None if signed_in && self.not_connected => FolderSyncScreen {
                phase: FolderSyncPhase::NotConnected,
                ..FolderSyncScreen::default()
            },
            None if signed_in => FolderSyncScreen {
                phase: FolderSyncPhase::Off,
                can_delete_remote: self.has_entry
                    && self.owner_cached
                    && !self.deleted
                    && !self.owner_denied,
                deleted: self.deleted,
                // This runs every few seconds, so the folder is looked at last.
                on_account: if !self.deleted && !self.on_account.is_empty() && self.holds_no_files()
                {
                    self.on_account.clone()
                } else {
                    Vec::new()
                },
                ..FolderSyncScreen::default()
            },
            None if reaching => FolderSyncScreen {
                phase: FolderSyncPhase::Unreachable,
                ..FolderSyncScreen::default()
            },
            None => FolderSyncScreen::default(),
        };
        screen.last_error = self
            .action_error
            .clone()
            .or_else(|| self.last_error.clone())
            .or_else(|| self.text_problem.clone());
        screen.attention = screen
            .attention
            .or_else(|| approvals_attention(self.invited_waiting, self.devices_waiting));
        screen
    }

    /// Takes how many approvals wait for you, which the window says wherever
    /// you are.
    pub(super) fn set_waiting_approvals(&mut self, invited: usize, devices: usize) {
        self.invited_waiting = invited;
        self.devices_waiting = devices;
    }

    /// Whether the open workspace has no file sync would carry yet.
    fn holds_no_files(&self) -> bool {
        self.engine
            .as_ref()
            .is_some_and(|engine| engine.holds_synced_files().is_ok_and(|holds| !holds))
    }

    /// Takes the workspaces of your account that this computer doesn't
    /// keep, which an empty folder offers.
    pub(super) fn set_on_account(&mut self, workspaces: Vec<(sync_protocol::types::Id, String)>) {
        self.on_account = workspaces;
    }

    /// Lets the open notes save to their files again, as nothing sends
    /// what their documents take. Their windows hear of it next round.
    fn free_notes(&mut self) {
        if let Some(sync) = self.sync.as_mut() {
            self.freed.extend(sync.leave_every_editor());
        }
        self.open_notes.set(false, false);
    }

    /// A folder that keeps `open_notes` up to date, forwards live progress
    /// updates to `progress_sink`, and yields bulk transfers on
    /// `yield_transfer`.
    pub(super) fn telling(
        open_notes: Arc<OpenNotes>,
        progress_sink: Option<ProgressSink>,
        yield_transfer: Option<Arc<AtomicBool>>,
    ) -> Self {
        Self {
            open_notes,
            progress_sink,
            yield_transfer,
            ..Self::default()
        }
    }

    /// Writes what you typed in the open notes to the disk now, and says
    /// whether all of it is there. It runs between two rounds, and sync
    /// can't go on once this returned false.
    pub(super) fn save_typing(&mut self) -> bool {
        self.typing_sync().is_none_or(WorkspaceSync::save_typing)
    }

    /// [`Self::save_typing`] for sync that goes on afterwards.
    pub(super) fn sign_typing(&mut self) -> bool {
        self.typing_sync().is_none_or(WorkspaceSync::sign_typing)
    }

    /// [`Self::save_typing`] after the quit dropped a round halfway. The
    /// thread has to end after it.
    pub(super) fn save_typing_of_dropped_round(&mut self) -> bool {
        self.typing_sync()
            .is_none_or(WorkspaceSync::save_typing_of_dropped_round)
    }

    /// The sync with notes open. Those of a folder that waits for a reset
    /// left their documents.
    fn typing_sync(&mut self) -> Option<&mut WorkspaceSync> {
        let held = self.reset_held;
        self.sync
            .as_mut()
            .filter(|sync| !held && sync.text_active())
    }

    fn drop_sync(&mut self) {
        self.free_notes();
        self.sync = None;
    }

    /// Takes the workspace the windows show, and opens its journal when
    /// the folder syncs.
    pub(super) fn attach(
        &mut self,
        engine: Option<Arc<WorkspaceEngine>>,
        service: Option<&SyncService>,
        store: &Secrets,
        app_data: &Path,
    ) {
        if !self.save_typing() {
            tracing::error!("words typed in the workspace before aren't on disk");
        }
        self.drop_sync();
        self.live = Live::default();
        self.last_error = None;
        self.action_error = None;
        self.rebuild = false;
        self.came_back = false;
        self.not_connected = false;
        self.account_lost = None;
        self.deleted = false;
        self.owner_cached = false;
        self.has_entry = false;
        self.owner_denied = false;
        self.heard = engine.as_ref().map(|engine| engine.subscribe());
        self.engine = engine;
        self.open(service, store, app_data);
    }

    fn open(&mut self, service: Option<&SyncService>, store: &Secrets, app_data: &Path) {
        let Some(engine) = self.engine.clone() else {
            return;
        };
        let Ok(registry) = Registry::open(app_data) else {
            return;
        };
        let Some(entry) = registry.of_folder(engine.root()).cloned() else {
            self.has_entry = false;
            self.deleted = false;
            self.owner_cached = false;
            if let Some(service) = service {
                // A copy of a synced folder carries the journal of this device.
                let device = service.credentials().keys.device();
                self.not_connected = crate::sync::workspace::rebuild::journal_workspace(
                    engine.root(),
                    &device,
                    &**store,
                )
                .is_some();
            }
            return;
        };
        self.has_entry = true;
        self.deleted = entry.deleted;
        self.owner_cached = entry.owner;
        if entry.deleted || !entry.on || self.sync.is_some() {
            return;
        }
        let Some(service) = service else {
            return;
        };
        match WorkspaceSync::open(
            engine,
            service.credentials().clone(),
            store.clone(),
            &registry,
        ) {
            Ok(sync) => self.connected(sync),
            Err(SyncError::Check("sync_restore_lost")) => {
                self.account_lost = crate::sync::workspace::restore::lost_with_its_server(
                    &entry,
                    service.credentials(),
                    &**store,
                )
                .ok()
                .flatten();
            }
            Err(SyncError::Check("sync_journal_lost" | "sync_journal_rollback")) => {
                self.rebuild = true;
            }
            Err(SyncError::Check("sync_folder_not_connected")) => self.not_connected = true,
            Err(error) => self.last_error = Some(folder_message(&error)),
        }
    }

    /// Takes a live sync and the facts its policy gives about this folder.
    fn connected(&mut self, mut sync: WorkspaceSync) {
        // The sync this one replaces held the open notes' documents.
        self.free_notes();
        sync.set_progress_sink(self.progress_sink.clone());
        sync.set_transfer_interrupt(self.yield_transfer.clone());
        self.has_entry = true;
        self.deleted = false;
        self.owner_cached = sync.may_set_up_again();
        self.owner_denied = false;
        self.sync = Some(sync);
    }

    /// Whether the windows show the workspace in `folder`.
    pub(super) fn shows(&self, folder: &Path) -> bool {
        let canonical = |path: &Path| std::fs::canonicalize(path).ok();
        self.engine.as_ref().is_some_and(|engine| {
            canonical(engine.root()).is_some() && canonical(engine.root()) == canonical(folder)
        })
    }

    /// Downloads the remote workspace `workspace` into the open folder
    /// (§15, §18).
    pub(super) async fn download(
        &mut self,
        service: &mut SyncService,
        workspace: sync_protocol::types::Id,
        app_data: &Path,
    ) -> Result<(), SyncError> {
        let engine = self
            .engine
            .clone()
            .ok_or_else(|| SyncError::Invalid("Choose a folder first.".into()))?;
        // A member invited back resumes in the folder they kept (§8).
        if let Some(sync) = self.sync.as_mut().filter(|s| s.workspace() == workspace) {
            if !sync.check_access_again(service).await? {
                return Err(SyncError::Invalid(
                    "Can't read that workspace yet. Try again in a moment.".into(),
                ));
            }
            self.last_error = None;
            return Ok(());
        }
        let mut registry = Registry::open(app_data)?;
        // Each workspace has one folder on a computer (§15).
        let server = service.client().base().to_owned();
        if let Some(entry) =
            registry.of_workspace(&server, &service.credentials().account, &workspace)
            && entry.folder.exists()
            && !entry.is_replaced()
            && !self.shows(&entry.folder)
        {
            return Err(SyncError::Invalid(format!(
                "This computer keeps that workspace in {}. Open that folder.",
                entry.folder.display()
            )));
        }
        // The folder you synced before connects to the workspace an owner
        // set up again (§14); it matches rather than downloads.
        let rejoining = registry
            .of_folder(engine.root())
            .is_some_and(|entry| entry.workspace != workspace);
        let sync = if rejoining {
            // The old workspace's sync lets go of the folder's journal; the
            // next tick opens it again after a failure.
            self.drop_sync();
            WorkspaceSync::rejoin(service, engine, workspace, &mut registry).await?
        } else {
            WorkspaceSync::download(service, engine, workspace, &mut registry).await?
        };
        self.connected(sync);
        self.last_error = None;
        self.action_error = None;
        self.not_connected = false;
        Ok(())
    }

    /// Lets go of the device a reset retired. While `waits` names the
    /// workspace of this folder, it stays out of sync until that workspace
    /// accepts the reset (§7) and the folder connects again.
    pub(super) fn after_reset(&mut self, waits: &[sync_protocol::types::Id], app_data: &Path) {
        self.drop_sync();
        self.live = Live::default();
        self.rebuild = false;
        self.not_connected = false;
        self.account_lost = None;
        self.last_error = None;
        self.action_error = None;
        self.on_account.clear();
        self.set_waiting_approvals(0, 0);
        self.reset_held = self
            .workspace_of_folder(app_data)
            .is_some_and(|w| waits.contains(&w));
    }

    /// Holds the open folder while `waits` names its workspace, which has
    /// yet to accept your reset (§7).
    pub(super) fn hold_for_reset(&mut self, waits: &[sync_protocol::types::Id], app_data: &Path) {
        self.reset_held = self
            .workspace_of_folder(app_data)
            .is_some_and(|w| waits.contains(&w));
    }

    /// The workspace the registry maps this folder to.
    pub(super) fn workspace_of_folder(&self, app_data: &Path) -> Option<sync_protocol::types::Id> {
        let engine = self.engine.as_ref()?;
        let registry = Registry::open(app_data).ok()?;
        registry
            .of_folder(engine.root())
            .map(|entry| entry.workspace)
    }

    /// Set up sync again from a reset owner's new card (§14).
    pub(super) async fn set_up_after_reset(
        &mut self,
        service: &mut SyncService,
        retired: Option<sync_protocol::types::Id>,
        app_data: &Path,
    ) -> Result<(), SyncError> {
        let engine = self
            .engine
            .clone()
            .ok_or_else(|| SyncError::Invalid("Open the workspace's folder first.".into()))?;
        let mut registry = Registry::open(app_data)?;
        // After a restart the journal in the folder names the retired card.
        let device = service.credentials().keys.device();
        let retired = retired.or_else(|| {
            let workspace = registry.of_folder(engine.root())?.workspace;
            crate::sync::workspace::rebuild::earlier_journal(
                engine.root(),
                &device,
                workspace,
                &*service.secrets(),
            )
        });
        let sync =
            WorkspaceSync::set_up_after_reset(service, engine, &mut registry, retired).await?;
        self.connected(sync);
        self.reset_held = false;
        self.not_connected = false;
        self.account_lost = None;
        self.last_error = None;
        self.action_error = None;
        Ok(())
    }

    /// Whether a round found the server no longer takes this session.
    pub(super) fn take_session_ended(&mut self) -> bool {
        std::mem::take(&mut self.session_ended)
    }

    /// Whether you asked to reset your devices.
    pub(super) fn take_reset_wanted(&mut self) -> bool {
        std::mem::take(&mut self.reset_wanted)
    }

    /// The open workspace's sync, when it syncs.
    pub(super) fn sync_mut(&mut self) -> Option<&mut WorkspaceSync> {
        self.sync.as_mut()
    }

    /// Whether a note's document is open.
    pub(super) fn text_active(&self) -> bool {
        self.sync.as_ref().is_some_and(WorkspaceSync::text_active)
    }

    /// Whether the last round followed the realtime channel, so the next
    /// one waits by itself for something to do.
    pub(super) fn followed(&self) -> bool {
        self.followed
    }

    /// Whether the open workspace has catch-up or transfer work to start at
    /// once, rather than waiting for the next idle tick.
    pub(super) fn needs_round(&self) -> bool {
        if self.reset_held || self.unreached.resting() || self.last_error.is_some() {
            return false;
        }
        self.sync.as_ref().is_some_and(WorkspaceSync::needs_round)
    }

    /// A request of the account failed for its connection, so the realtime
    /// channel is most likely gone too.
    pub(super) fn connection_lost(&mut self) {
        if self.live.connected() {
            self.live.disconnect();
        }
    }

    /// Whether a change went out or came in within `time`.
    pub(super) fn busy(&self, time: std::time::Duration) -> bool {
        self.live.moved_within(time)
    }

    /// Whether the open workspace syncs and isn't paused, so a round's
    /// pull may wait for new records.
    pub(super) fn waits(&self) -> bool {
        self.sync
            .as_ref()
            .is_some_and(|sync| !sync.paused() && sync.status().ended.is_none())
    }

    /// One round, unless you paused sync, when a workspace that syncs is
    /// open. With `long`, it follows the realtime channel until a frame,
    /// the minute's pull, `wake`, a change in the workspace's files or the
    /// time `long` gives, when the thread has more to do, and while the
    /// channel is down its pull waits up to the longest pull wait. A
    /// failed round keeps the outbox and shows why.
    pub(super) async fn round(
        &mut self,
        service: Option<&mut SyncService>,
        store: &Secrets,
        app_data: &Path,
        long: Option<std::time::Instant>,
        wake: &tokio::sync::Notify,
        text: &crate::text_bridge::TextBridge,
    ) {
        self.followed = false;
        if service.is_none() || self.reset_held {
            self.free_notes();
        }
        text.release(std::mem::take(&mut self.freed));
        let Some(service) = service else {
            text.set_served(false);
            return;
        };
        if self.reset_held {
            text.set_served(false);
            return;
        }
        let left_behind = |sync: &WorkspaceSync| sync.is_left_behind();
        if self.sync.as_ref().is_some_and(left_behind) {
            tracing::info!("the synced folder is back, so its sync opens again");
            self.drop_sync();
            self.live = Live::default();
            self.came_back = true;
        }
        self.open(Some(service), store, app_data);
        if self.came_back
            && let Some(sync) = self.sync.as_mut()
        {
            sync.folder_came_back();
            self.came_back = false;
        }
        if self.rebuild
            && let Some(engine) = self.engine.clone()
            && let Ok(mut registry) = Registry::open(app_data)
        {
            match WorkspaceSync::rebuild(service, engine, &mut registry).await {
                Ok(sync) => {
                    self.connected(sync);
                    self.rebuild = false;
                }
                Err(error) => {
                    self.last_error = Some(folder_message(&error));
                    text.set_served(false);
                    return;
                }
            }
        }
        let Some(sync) = self.sync.as_mut() else {
            text.set_served(false);
            return;
        };
        text.set_served(true);
        sync.follow_changes();
        text.serve(sync);
        let interactive = sync.text_active() || text.has_work();
        sync.set_upload_turn(if interactive {
            INTERACTIVE_UPLOAD_TURN
        } else {
            BULK_UPLOAD_TURN
        });
        self.open_notes
            .set(sync.text_active(), long.is_some() && self.live.connected());
        // A note that couldn't enter text mode asks again 2 seconds on, so
        // the wait below ends by then.
        let until = text
            .next_ask_again()
            .into_iter()
            .chain(long)
            .min()
            .map(tokio::time::Instant::from_std);
        let resting = self.unreached.resting();
        let result = if sync.paused() {
            sync.capture().map(|_| ())
        } else if resting {
            // What you type still reaches the disk.
            if self.unreached.tick_due() && sync.text_active() {
                sync.sign_text_offline()
            } else {
                Ok(())
            }
        } else {
            let live = &mut self.live;
            let events = &mut self.heard;
            let yield_flag = self.yield_transfer.clone();
            let changes = async {
                loop {
                    match events.as_mut() {
                        Some(events) => match events.recv().await {
                            Ok(event) => {
                                if event.source != local_core::EventSource::Sync
                                    && let Some(flag) = &yield_flag
                                {
                                    flag.store(true, Ordering::Relaxed);
                                }
                                wake.notify_one();
                            }
                            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                                if let Some(flag) = &yield_flag {
                                    flag.store(true, Ordering::Relaxed);
                                }
                                wake.notify_one();
                            }
                            Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                                std::future::pending::<()>().await;
                            }
                        },
                        None => std::future::pending::<()>().await,
                    }
                }
            };
            let step = async {
                if long.is_some() {
                    live.step_until(sync, service, wake, until)
                        .await
                        .map(|_| ())
                } else {
                    sync.round_until(service, 0, wake).await.map(|_| ())
                }
            };
            tokio::select! {
                result = step => result,
                () = changes => Ok(()),
            }
        };
        match result {
            Ok(()) if resting => {}
            Ok(()) => {
                self.unreached = Unreached::default();
                self.followed = long.is_some() && self.live.connected();
                self.last_error = self
                    .sync
                    .as_ref()
                    .is_some_and(WorkspaceSync::key_stopped)
                    .then(|| KEY_STOP.to_owned());
            }
            Err(error) => {
                tracing::warn!(kind = ?error.code(), "a sync round failed");
                let mut first_try = false;
                // The channel most likely went with the connection, though
                // nothing says so.
                if matches!(error, SyncError::Network(_)) {
                    first_try = self.unreached.failures == 0 && !error.waited_out();
                    self.connection_lost();
                    self.unreached.failed();
                }
                self.session_ended = error.code() == Some("unauthorized");
                // The server closes a connection that rests, and a request
                // can leave just as it does. The next try, a second or two
                // on, tells that from a server you can't reach.
                if !first_try {
                    self.last_error = Some(folder_message(&error));
                }
            }
        }
        if self.sync.as_ref().is_some_and(|sync| sync.revoke_due()) {
            let device = service.credentials().keys.device();
            let revoked = match crate::sync::shares::ShareBook::open(app_data, device) {
                Ok(book) => service.revoke_shares_again(&book).await,
                Err(error) => Err(error),
            };
            match revoked {
                Ok(()) => {
                    let saved = self.sync.as_mut().map(|sync| sync.revoked_again());
                    if let Some(Err(error)) = saved {
                        tracing::warn!(kind = ?error.code(), "keeping the revocation failed");
                    }
                }
                Err(error) => tracing::warn!(kind = ?error.code(), "revoking links again failed"),
            }
        }
        if let Some(sync) = self.sync.as_mut() {
            if sync.take_text_reports().contains(&"sync_text_conflict") {
                self.text_problem = Some(TEXT_CONFLICT.into());
            } else if !sync
                .text_reviews()
                .iter()
                .any(|review| review.kind == TextReviewKind::Disagrees)
            {
                self.text_problem = None;
            }
        }
        if !self.owner_denied
            && let Some(owner) = self.sync.as_ref().map(WorkspaceSync::may_set_up_again)
        {
            self.owner_cached = owner;
            if let Ok(mut registry) = Registry::open(app_data)
                && let Some(engine) = &self.engine
                && let Some(entry) = registry.of_folder(engine.root()).cloned()
                && !entry.deleted
            {
                // This sync may have opened on the journal of a folder that
                // came back, with another workspace still in the window.
                if engine.is_there() {
                    let _ = registry.note_local(&entry, engine.manifest().id);
                }
                if entry.owner != owner {
                    let _ = registry.update(&entry.server, &entry.account, &entry.workspace, |e| {
                        e.owner = owner;
                    });
                }
            }
        }
    }

    /// Carries out what you did in the section. Returns whether the action
    /// succeeded.
    pub(super) async fn act(
        &mut self,
        action: FolderSyncAction,
        service: Option<&mut SyncService>,
        app_data: &Path,
    ) -> bool {
        self.action_error = None;
        let deleting = matches!(action, FolderSyncAction::DeleteSyncedCopy);
        let result = self.try_act(action, service, app_data).await;
        if let Err(error) = result {
            if error.code() == Some("unauthorized") {
                self.session_ended = true;
            }
            if deleting {
                if error.code() == Some("forbidden") {
                    self.owner_denied = true;
                    self.owner_cached = false;
                    if let Ok(mut registry) = Registry::open(app_data)
                        && let Some(entry) = self
                            .engine
                            .as_ref()
                            .and_then(|engine| registry.of_folder(engine.root()))
                            .cloned()
                    {
                        let _ =
                            registry.update(&entry.server, &entry.account, &entry.workspace, |e| {
                                e.owner = false;
                            });
                    }
                }
                self.action_error = Some(delete_message(&error));
            } else {
                self.action_error = Some(folder_message(&error));
            }
            return false;
        }
        true
    }

    async fn try_act(
        &mut self,
        action: FolderSyncAction,
        service: Option<&mut SyncService>,
        app_data: &Path,
    ) -> Result<(), SyncError> {
        let mut registry = Registry::open(app_data)?;
        match action {
            FolderSyncAction::TurnOn => {
                let (Some(engine), Some(service)) = (self.engine.clone(), service) else {
                    return Err(SyncError::Invalid(
                        "Sign in to a sync account to sync this workspace.".into(),
                    ));
                };
                let known = registry.of_folder(engine.root()).cloned();
                let sync = match known {
                    Some(entry) if entry.deleted => {
                        Box::pin(WorkspaceSync::turn_on_after_delete(
                            service,
                            engine,
                            &mut registry,
                        ))
                        .await?
                    }
                    Some(entry)
                        if entry.server == service.client().base()
                            && entry.account == service.credentials().account =>
                    {
                        WorkspaceSync::turn_on_again(
                            engine,
                            service.credentials().clone(),
                            service.secrets(),
                            &mut registry,
                        )?
                    }
                    _ => {
                        let name = crate::workspace::folder_name(engine.root());
                        // A workspace your account has isn't made twice.
                        let same = Box::pin(crate::sync::workspace::synced_workspaces(service))
                            .await?
                            .into_iter()
                            .find(|(_, other)| same_name(other, &name));
                        if let Some((workspace, other)) = same {
                            if !self.holds_no_files() {
                                return Err(SyncError::Invalid(format!(
                                    "Your account already has a workspace named {other}. Rename its folder to keep both."
                                )));
                            }
                            return Box::pin(self.download(service, workspace, app_data)).await;
                        }
                        Box::pin(WorkspaceSync::turn_on(
                            service,
                            engine,
                            &name,
                            &mut registry,
                        ))
                        .await?
                    }
                };
                self.connected(sync);
                self.last_error = None;
            }
            FolderSyncAction::DownloadHere(workspace) => {
                let Some(service) = service else {
                    return Err(SyncError::Invalid(
                        "Sign in to a sync account to download a workspace.".into(),
                    ));
                };
                Box::pin(self.download(service, workspace, app_data)).await?;
            }
            FolderSyncAction::TurnOff => {
                self.free_notes();
                if let Some(sync) = self.sync.take() {
                    let owner = sync.may_set_up_again();
                    sync.turn_off(&mut registry)?;
                    self.owner_cached = owner;
                    self.has_entry = true;
                    self.deleted = false;
                }
                self.live = Live::default();
                self.last_error = None;
            }
            FolderSyncAction::DeleteSyncedCopy => {
                let Some(engine) = self.engine.clone() else {
                    return Err(SyncError::Invalid(
                        "Sign in to delete this workspace's synced copy.".into(),
                    ));
                };
                let Some(service) = service else {
                    return Err(SyncError::Invalid(
                        "Sign in to delete this workspace's synced copy.".into(),
                    ));
                };
                if let Some(sync) = self.sync.as_ref() {
                    Box::pin(sync.delete_synced(service, &mut registry)).await?;
                    self.drop_sync();
                    self.live = Live::default();
                } else {
                    let Some(entry) = registry.of_folder(engine.root()).cloned() else {
                        return Err(SyncError::Invalid("This folder doesn't sync.".into()));
                    };
                    Box::pin(WorkspaceSync::delete_turned_off(
                        service,
                        &mut registry,
                        &entry,
                    ))
                    .await?;
                    self.owner_cached = entry.owner;
                }
                self.has_entry = true;
                self.deleted = true;
                self.owner_denied = false;
                self.rebuild = false;
                self.reset_held = false;
                self.account_lost = None;
                self.not_connected = false;
                self.text_problem = None;
                self.last_error = None;
            }
            FolderSyncAction::Pause | FolderSyncAction::Resume => {
                if let Some(sync) = self.sync.as_mut() {
                    sync.set_paused(&mut registry, action == FolderSyncAction::Pause)?;
                    self.owner_cached = sync.may_set_up_again();
                }
                if action == FolderSyncAction::Resume {
                    self.last_error = None;
                }
            }
            FolderSyncAction::Choose { rid, key } => {
                if let Some(sync) = self.sync.as_mut() {
                    sync.choose(rid, key)?;
                }
            }
            FolderSyncAction::KeepLastGood(rid) => {
                if let Some(sync) = self.sync.as_mut() {
                    sync.keep_last_good(rid)?;
                }
            }
            FolderSyncAction::KeepHeld { rid, choice, shown } => {
                if let Some(sync) = self.sync.as_mut() {
                    sync.resolve_shown(rid, choice, &shown)?;
                }
            }
            FolderSyncAction::SyncChat(folder) => {
                if let Some(sync) = self.sync.as_mut() {
                    sync.sync_chat_anyway(&folder)?;
                }
            }
            FolderSyncAction::ConfirmFolder(folder) => {
                if let Some(sync) = self.sync.as_mut() {
                    sync.confirm_held_root(&folder)?;
                }
            }
            FolderSyncAction::RestoreMarker(domain) => {
                if let Some(sync) = self.sync.as_mut() {
                    sync.restore_domain_marker(domain)?;
                }
            }
            FolderSyncAction::RestoreArchived(index) | FolderSyncAction::DiscardArchived(index) => {
                let restore = matches!(action, FolderSyncAction::RestoreArchived(_));
                if let Some(sync) = self.sync.as_mut() {
                    sync.resolve_archived(index, restore)?;
                }
            }
            FolderSyncAction::ConfirmDeletedAway(path) => {
                if let Some(sync) = self.sync.as_mut() {
                    sync.confirm_deleted_away(&path)?;
                }
            }
            FolderSyncAction::KeepDeletedAway(path) => {
                if let Some(sync) = self.sync.as_mut() {
                    sync.keep_deleted_away(&path)?;
                }
            }
            FolderSyncAction::DismissRestore => {
                if let Some(sync) = self.sync.as_mut() {
                    sync.dismiss_restore_alert()?;
                }
            }
            // The account screens take it from here: a new sign-in, then
            // the emailed code.
            FolderSyncAction::ResetDevices => self.reset_wanted = true,
            FolderSyncAction::SetUpAgain if self.account_lost.is_some() => {
                let Some(service) = service else {
                    return Err(SyncError::Invalid(
                        "Sign in to a sync account to set this workspace up again.".into(),
                    ));
                };
                Box::pin(self.set_up_after_reset(service, self.account_lost, app_data)).await?;
            }
            FolderSyncAction::SetUpAgain => {
                // While their records are still where the old sync keeps
                // them.
                self.free_notes();
                let (Some(sync), Some(service)) = (self.sync.as_mut(), service) else {
                    return Err(SyncError::Invalid(
                        "Sign in to a sync account to set this workspace up again.".into(),
                    ));
                };
                let fresh = Box::pin(sync.set_up_again(service, &mut registry)).await?;
                self.connected(fresh);
            }
            FolderSyncAction::Connect => {
                let (Some(engine), Some(service)) = (self.engine.clone(), service) else {
                    return Err(SyncError::Invalid(
                        "Sign in to a sync account to sync this workspace.".into(),
                    ));
                };
                let named = match registry.of_folder(engine.root()) {
                    Some(entry) => Some((entry.server.clone(), entry.account, entry.workspace)),
                    None => crate::sync::workspace::rebuild::journal_workspace(
                        engine.root(),
                        &service.credentials().keys.device(),
                        &*service.secrets(),
                    ),
                };
                let Some((server, account, workspace)) = named else {
                    return Err(SyncError::Invalid("This folder doesn't sync.".into()));
                };
                registry.connect(&server, account, workspace, engine.root())?;
                let sync = Box::pin(WorkspaceSync::rebuild(service, engine, &mut registry)).await?;
                self.connected(sync);
                self.reset_held = false;
                self.not_connected = false;
                self.last_error = None;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{HeldEntry, approvals_attention, attention, folder_message, waiting};

    #[test]
    fn a_server_out_of_reach_says_only_that() {
        let error = crate::sync::SyncError::Network("timed out".into());
        assert_eq!(folder_message(&error), "The sync server can't be reached.");
    }

    #[test]
    fn the_window_names_the_section_that_answers_an_approval() {
        assert_eq!(approvals_attention(0, 0), None);
        let line = |invited, devices| approvals_attention(invited, devices).unwrap();
        assert!(line(0, 1).starts_with("A new device"));
        assert!(line(0, 1).contains("Settings > Account"));
        assert!(line(0, 2).starts_with("New devices"));
        assert!(line(1, 1).contains("Settings > Sync"));
        assert!(line(2, 0).starts_with("People you invited"));
    }

    #[test]
    fn a_file_held_from_more_people_says_so_in_the_window() {
        let held = |copy| {
            [HeldEntry {
                rid: sync_protocol::types::Id([1; 16]),
                path: "Plan.md".into(),
                copy,
                shown: Default::default(),
            }]
        };
        let line = attention(waiting(&[], &[], &held(true)).len(), 0).unwrap();
        assert!(line.starts_with("Files wait for you in Settings > Sync"));
        assert_eq!(attention(waiting(&[], &[], &held(false)).len(), 0), None);
    }
}

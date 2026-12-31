//! The account backend that talks to a sync server: it runs the flows of
//! `crate::sync` on its own thread, with its own async runtime, and keeps
//! the screens' state in step with them.
//!
//! It remembers the server address in the app's data folder and keeps the
//! device's secrets only in the credential store it gets.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sync_protocol::records::KitPayload;
use sync_protocol::types::Id;
use zeroize::Zeroizing;

use super::folder::{Folder, OpenNotes};
use super::members::Membership;
use super::share::Sharing;
use super::{
    AccountAction, AccountBackend, AccountPhase, AccountScreen, AccountWorkspace, AlertEntry,
    ApprovalView, DeviceEntry, InvitationStage, InvitationView, KitReplacementView, KitView,
    RecoveryView, RemovalView, RequestEntry, SIGN_IN_AGAIN, SignOutView, SignedInView, fingerprint,
    link_sentence, policy_change_sentence, problem_text, removed_change_sentence, short_id,
};
use crate::folder_sync::{
    FolderSyncAction, FolderSyncBackend, FolderSyncPhase, FolderSyncScreen, SyncProgress,
};
use crate::members::{MembersAction, MembersBackend, MembersScreen, role_name};
use crate::shares::{ShareAction, ShareBackend, ShareScreen};
use crate::sync::approval::{Candidate, CandidateStep, OutstandingOffer, PendingDevice};
use crate::sync::device::{DeviceSignIn, Joined, SignedIn, StoredDevice, join, server_address};
use crate::sync::device_list::{DeviceAlert, DeviceList};
use crate::sync::invitations::{InvitationLink, OpenedInvitation, open_signed_out};
use crate::sync::joining::InvitedCandidate;
use crate::sync::recovery::{Recovery, RecoveryReview, open_kit};
use crate::sync::registry::Registry;
use crate::sync::upkeep::Upkeep;
use crate::sync::workspace::check_profile;
use crate::sync::{DeviceCredentials, KeptHeads, RemoteWorkspace, Secrets, SyncError, SyncService};

/// The file in the app's data folder that remembers the server address.
pub const ACCOUNT_FILE: &str = "sync-account.json";

/// How often the backend looks for offers, codes and new requests, and
/// how long it rests between sync rounds whose pull didn't wait.
const TICK: Duration = Duration::from_secs(2);
/// How long letting go of the account waits for the last words, well under
/// the 5 seconds Windows gives an app as its session ends.
const LAST_WORDS: Duration = Duration::from_secs(2);
/// How long what the thread is doing may go on then. A server that doesn't
/// answer would hold it up for 20 seconds and more.
const FINISH_WITHIN: Duration = Duration::from_secs(1);
/// How long the thread rests between rounds while a note is open.
const TEXT_WAIT: Duration = Duration::from_millis(50);
/// How long the thread looks for something you did between two rounds that
/// follow the realtime channel. Those rounds wait by themselves.
const LIVE_WAIT: Duration = Duration::from_millis(5);
/// How often the account refreshes.
const REFRESH_EVERY: Duration = Duration::from_secs(10);
/// How often it does while changes go back and forth, as while two people
/// write. Each request holds the next change up by a round trip.
const REFRESH_BUSY: Duration = Duration::from_secs(60);
/// How long after a change the next one is likely.
const BUSY_FOR: Duration = Duration::from_secs(5);
/// The time for changes between two parts of a refresh.
const PART_GAP: Duration = Duration::from_millis(250);
/// The time for changes between two parts while they go back and forth.
const PART_GAP_BUSY: Duration = Duration::from_secs(3);
/// The first wait before Noura connects again to a server it couldn't
/// reach, which doubles after each failed try.
const RECONNECT_FIRST: Duration = Duration::from_secs(2);
/// The longest wait between tries.
const RECONNECT_MOST: Duration = Duration::from_secs(60);

/// The server a device that never chose one signs in to: Noura's own.
pub const DEFAULT_SERVER: &str = "https://sync.noura.app";

/// The server to sign in to for the address you typed: Noura's own when you
/// left it empty.
pub(super) fn sign_in_server(typed: &str) -> Result<String, &'static str> {
    if typed.trim().is_empty() {
        return Ok(DEFAULT_SERVER.to_owned());
    }
    server_address(typed)
}

#[derive(Serialize, Deserialize)]
struct Remembered {
    server: String,
    /// Set when migration found another profile already claimed this
    /// folder's old sync device.
    #[serde(default, rename = "signInAgain")]
    sign_in_again: bool,
}

impl Default for Remembered {
    fn default() -> Self {
        Self {
            server: DEFAULT_SERVER.to_owned(),
            sign_in_again: false,
        }
    }
}

/// Opens a web page in the system browser.
pub type OpenBrowser = Arc<dyn Fn(&str) -> std::io::Result<()> + Send + Sync>;

/// Returns this computer's operating-system display name, if available.
pub type DeviceNameProvider = Arc<dyn Fn() -> Option<String> + Send + Sync>;

struct Shared {
    screen: Mutex<AccountScreen>,
    folder: Mutex<FolderSyncScreen>,
    share: Mutex<ShareShown>,
    members: Mutex<MembersScreen>,
    wake: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// Ends a round's waiting pull when a message arrives.
    interrupt: tokio::sync::Notify,
    /// Signals an in-flight bulk transfer to yield at the next segment
    /// boundary for interactive work, typing, or user actions.
    yield_transfer: Arc<AtomicBool>,
    /// When the app let go of the account. It stays set.
    leaving: tokio::sync::watch::Sender<Option<tokio::time::Instant>>,
    /// The notes whose last words only the thread can save.
    open_notes: Arc<OpenNotes>,
    /// The [`LiveAccount::save_typing`] the thread hasn't started on yet.
    typing_save: Mutex<Option<TypingSave>>,
    /// Where the windows reach text-mode notes.
    text: Arc<crate::text_bridge::TextBridge>,
    /// Where the open workspace's runs take their leases, while it syncs
    /// (sync-v2.md §34).
    lease_site: Mutex<Option<crate::LeaseSite>>,
    /// Where the open workspace's run blobs and browser state go, while it
    /// syncs (sync-v2.md §35).
    run_blob_site: Mutex<Option<crate::RunBlobSite>>,
}

/// The share dialog as the windows see it, and the order of what you did
/// in it.
#[derive(Default)]
struct ShareShown {
    screen: ShareScreen,
    /// The number of your latest share action.
    latest: u64,
    /// The number of your latest Close.
    closed: u64,
}

/// What the backend's thread hears from the windows.
enum Message {
    Account(AccountAction),
    Folder(FolderSyncAction),
    /// A share action, with its number.
    Share(u64, ShareAction),
    Members(MembersAction),
    Attach(Option<Arc<local_core::WorkspaceEngine>>),
    /// A window waits for a turn of the note documents.
    TextWork,
    /// Save what you typed, and say whether it's on disk.
    SaveTyping(tokio::sync::watch::Sender<Option<bool>>),
    /// Moves the clock of waiting requests, for a test.
    #[cfg(feature = "test-hooks")]
    MoveRequestClock(Duration),
    /// Makes the account's refresh due and runs a tick, for a test, then
    /// answers.
    #[cfg(feature = "test-hooks")]
    RefreshNow(std::sync::mpsc::SyncSender<()>),
}

impl Shared {
    /// Ends the wait of a round, unless a tick does so within half a second.
    /// That asks less of the server than the whole round this would start.
    fn end_wait(&self) {
        if !self.open_notes.ticking.load(Ordering::SeqCst) {
            self.interrupt.notify_one();
        }
    }

    fn waiting_save(&self) -> std::sync::MutexGuard<'_, Option<TypingSave>> {
        self.typing_save
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn show_members(&self, screen: MembersScreen) {
        let mut shown = self.members.lock().unwrap_or_else(PoisonError::into_inner);
        if *shown == screen {
            return;
        }
        *shown = screen;
        drop(shown);
        self.wake();
    }

    /// Shows the dialog as share action `number` left it, unless you
    /// closed the dialog after that action.
    fn show_share(&self, number: u64, screen: ShareScreen) {
        let mut shown = self.share.lock().unwrap_or_else(PoisonError::into_inner);
        if number < shown.closed || shown.screen == screen {
            return;
        }
        shown.screen = screen;
        drop(shown);
        self.wake();
    }

    fn wake(&self) {
        let wake = self
            .wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    fn show_folder(&self, screen: FolderSyncScreen) {
        let mut shown = self.folder.lock().unwrap_or_else(PoisonError::into_inner);
        if *shown == screen {
            return;
        }
        *shown = screen;
        drop(shown);
        let wake = self
            .wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    fn show_folder_progress(&self, progress: Option<SyncProgress>) {
        let mut shown = self.folder.lock().unwrap_or_else(PoisonError::into_inner);
        if shown.phase != FolderSyncPhase::On || shown.ended.is_some() {
            return;
        }
        let mut changed = false;
        if progress.is_some() && !shown.syncing {
            shown.syncing = true;
            changed = true;
        }
        if shown.progress != progress {
            shown.progress = progress;
            changed = true;
        }
        if !changed {
            return;
        }
        drop(shown);
        self.wake();
    }

    fn update(&self, change: impl FnOnce(&mut AccountScreen)) {
        change(&mut self.screen.lock().unwrap_or_else(PoisonError::into_inner));
        let wake = self
            .wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(wake) = wake {
            wake();
        }
    }
}

/// The account backend of the desktop app.
pub struct LiveAccount {
    shared: Arc<Shared>,
    actions: Arc<Mutex<Sender<Message>>>,
    /// Says that the backend's thread saved the last words, or ended.
    saved: Mutex<Receiver<()>>,
    thread: Option<std::thread::ThreadId>,
    /// The backend's thread, which a test waits for.
    #[cfg(feature = "test-hooks")]
    driver: Option<std::thread::JoinHandle<()>>,
}

/// What became of a [`LiveAccount::save_typing`].
#[derive(Clone, Debug)]
pub struct TypingSave {
    asked: Instant,
    said: tokio::sync::watch::Receiver<Option<bool>>,
}

impl TypingSave {
    /// Whether every word you typed before the call is on disk, or `None`
    /// while the thread is at it. `Some(false)` also comes after
    /// [`LAST_WORDS`] without an answer, as while a request hangs. The words
    /// stay in their documents then, and may reach the disk later.
    pub fn on_disk(&self) -> Option<bool> {
        let gave_up = self.asked.elapsed() >= LAST_WORDS || self.said.has_changed().is_err();
        self.said.borrow().or(gave_up.then_some(false))
    }
}

/// Runs what the thread does, until the app lets go of the account and
/// [`FINISH_WITHIN`] passed.
struct Work {
    runtime: tokio::runtime::Runtime,
    leaving: tokio::sync::watch::Receiver<Option<tokio::time::Instant>>,
    /// Whether something was dropped halfway. Nothing starts after that.
    dropped: bool,
}

impl Work {
    fn is_leaving(&self) -> bool {
        self.leaving.borrow().is_some()
    }

    /// What `work` returns, or `None` when it was dropped.
    fn run<T>(&mut self, work: impl Future<Output = T>) -> Option<T> {
        let mut leaving = self.leaving.clone();
        let over = async {
            let since = leaving.wait_for(Option::is_some).await;
            match since.ok().and_then(|since| *since) {
                Some(since) => tokio::time::sleep_until(since + FINISH_WITHIN).await,
                None => std::future::pending().await,
            }
        };
        let done = self.runtime.block_on(async {
            tokio::select! {
                biased;
                () = over => None,
                done = work => Some(done),
            }
        });
        self.dropped |= done.is_none();
        done
    }
}

impl Drop for LiveAccount {
    /// The thread ends once it finds the sender gone. A round that waits
    /// for the server would hold it up to a minute, so this ends the wait.
    ///
    /// The process ends soon after, so while a note is open in its document
    /// this waits until the thread saved what you typed last, for
    /// [`LAST_WORDS`] at most.
    fn drop(&mut self) {
        let now = tokio::time::Instant::now();
        self.shared.leaving.send_replace(Some(now));
        self.shared.yield_transfer.store(true, Ordering::Relaxed);
        let (closed, _) = channel();
        drop(std::mem::replace(
            &mut *self.actions.lock().unwrap_or_else(PoisonError::into_inner),
            closed,
        ));
        self.shared.end_wait();
        let notes = &self.shared.open_notes;
        if !notes.any.load(Ordering::SeqCst) || self.thread == Some(std::thread::current().id()) {
            return;
        }
        let saved = self.saved.get_mut().unwrap_or_else(PoisonError::into_inner);
        if saved.recv_timeout(LAST_WORDS) == Err(RecvTimeoutError::Timeout) {
            tracing::error!("sync didn't save the last words in time");
        }
    }
}

impl LiveAccount {
    /// Starts the backend, which reads the server address from `app_data`
    /// and keeps the device's secrets in `store`, and opens the device
    /// page with `open_browser`.
    pub fn start(app_data: PathBuf, store: Secrets, open_browser: OpenBrowser) -> Self {
        Self::start_with_device_name(app_data, store, open_browser, Arc::new(|| None))
    }

    /// Starts the backend with a provider for this device's operating-system
    /// computer name (docs/workspace-format/sync-v2.md §7).
    pub fn start_with_device_name(
        app_data: PathBuf,
        store: Secrets,
        open_browser: OpenBrowser,
        device_name: DeviceNameProvider,
    ) -> Self {
        let remembered: Remembered = std::fs::read(app_data.join(ACCOUNT_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let shared = Arc::new(Shared {
            screen: Mutex::new(AccountScreen {
                server: remembered.server.clone(),
                problem: remembered.sign_in_again.then(|| SIGN_IN_AGAIN.to_owned()),
                ..AccountScreen::default()
            }),
            folder: Mutex::new(FolderSyncScreen::default()),
            share: Mutex::new(ShareShown::default()),
            members: Mutex::new(MembersScreen::default()),
            wake: Mutex::new(None),
            interrupt: tokio::sync::Notify::new(),
            yield_transfer: Arc::new(AtomicBool::new(false)),
            leaving: tokio::sync::watch::Sender::new(None),
            open_notes: Arc::default(),
            typing_save: Mutex::default(),
            text: Arc::default(),
            lease_site: Mutex::new(None),
            run_blob_site: Mutex::new(None),
        });
        let (sender, receiver) = channel();
        let actions = Arc::new(Mutex::new(sender));
        // A window that needs a note's document ends the waiting pull and
        // the rest between rounds: the note enters text mode before your
        // edit reaches its file, and a file sync hasn't captured keeps it
        // out. The thread ends when the sender goes, so this holds neither
        // side up.
        let interrupted = Arc::downgrade(&shared);
        let sending = Arc::downgrade(&actions);
        shared.text.set_wake(Arc::new(move || {
            if let Some(actions) = sending.upgrade() {
                let _ = actions
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .send(Message::TextWork);
            }
            if let Some(shared) = interrupted.upgrade() {
                shared.yield_transfer.store(true, Ordering::Relaxed);
                shared.interrupt.notify_one();
            }
        }));
        let progress_shared = Arc::downgrade(&shared);
        let progress_sink: crate::sync::workspace::ProgressSink = Arc::new(move |progress| {
            if let Some(shared) = progress_shared.upgrade() {
                shared.show_folder_progress(progress);
            }
        });
        let driver = Driver {
            shared: shared.clone(),
            app_data,
            store,
            open_browser,
            device_name,
            device_names: BTreeMap::new(),
            server: remembered.server,
            sign_in_again: remembered.sign_in_again,
            sign_in: None,
            candidate: None,
            service: None,
            workspaces: Vec::new(),
            requests: Vec::new(),
            offer: None,
            recovery: None,
            last_refresh: None,
            refreshing: Refreshing::Idle,
            last_part: None,
            members_last: false,
            upkeep: Upkeep::default(),
            folder: Folder::telling(
                shared.open_notes.clone(),
                Some(progress_sink),
                Some(shared.yield_transfer.clone()),
            ),
            sharing: Sharing::default(),
            membership: Membership::default(),
            invited: None,
            joined: None,
            download: None,
            unopened: BTreeSet::new(),
            reconnect: None,
            request_clock_ahead: Duration::ZERO,
            plan: None,
            reset_setup: None,
            reset: None,
            join_setup: None,
            recovery_setup: None,
            retired: None,
            reset_waits: Vec::new(),
            reset_requests: Vec::new(),
            changed_chains: Vec::new(),
            accepting: None,
            held_out: BTreeSet::new(),
            owned: BTreeSet::new(),
            leases: None,
            run_blobs: None,
        };
        let (says, saved) = channel();
        let spawned = std::thread::Builder::new()
            .name("noura-sync-account".into())
            // Debug builds stack several nested async sync/TLS/SQLite frames
            // on this single-threaded tokio runtime; 4 MiB of virtual stack
            // avoids overflowing Linux's 2 MiB default while demand-paging
            // keeps physical memory unchanged.
            .stack_size(4 * 1024 * 1024)
            .spawn(move || driver.run(receiver, says));
        if spawned.is_err() {
            shared.update(|screen| {
                screen.problem = Some("Sync couldn't start on this computer.".into());
            });
        }
        Self {
            shared,
            actions,
            saved: Mutex::new(saved),
            thread: spawned.as_ref().ok().map(|thread| thread.thread().id()),
            #[cfg(feature = "test-hooks")]
            driver: spawned.ok(),
        }
    }
}

impl LiveAccount {
    /// Wakes the backend's thread so the open workspace runs a sync round now,
    /// as returning to the app or a background refresh asks.
    pub fn wake(&self) {
        self.send(Message::TextWork);
    }

    /// Saves what you typed in the synced notes to the disk now, as when an
    /// app goes to the background. It returns at once, and the notes stay
    /// open. A call while one waits for the thread shares its answer.
    ///
    /// It covers the words the synced notes' documents hold. A note that
    /// isn't in its document saves as any other note does.
    pub fn save_typing(&self) -> TypingSave {
        let mut waiting = self.shared.waiting_save();
        if let Some(save) = waiting.as_ref().filter(|save| save.on_disk().is_none()) {
            return save.clone();
        }
        let (says, said) = tokio::sync::watch::channel(None);
        let save = TypingSave {
            asked: Instant::now(),
            said,
        };
        *waiting = Some(save.clone());
        let actions = self.actions.lock();
        let actions = actions.unwrap_or_else(PoisonError::into_inner);
        let _ = actions.send(Message::SaveTyping(says));
        self.shared.end_wait();
        save
    }

    /// Hands the backend's thread a message and ends the wait of a pull in
    /// flight, so the message doesn't wait for it.
    fn send(&self, message: Message) {
        let _ = self
            .actions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .send(message);
        self.shared.yield_transfer.store(true, Ordering::Relaxed);
        self.shared.interrupt.notify_one();
    }
}

#[cfg(feature = "test-hooks")]
impl LiveAccount {
    /// Moves the clock that waiting requests compare their age with.
    pub fn move_request_clock(&self, by: Duration) {
        self.send(Message::MoveRequestClock(by));
    }

    /// Runs the account's periodic refresh now, as 10 seconds without one
    /// would, and waits for it.
    pub fn refresh_now(&self) {
        let (done, finished) = std::sync::mpsc::sync_channel(1);
        self.send(Message::RefreshNow(done));
        let _ = finished.recv();
    }

    /// Stops the backend and waits for its thread to end, as quitting the
    /// app would, so another backend can start on the same data.
    pub fn stop(mut self) {
        let driver = self.driver.take();
        drop(self);
        if let Some(driver) = driver {
            let _ = driver.join();
        }
    }
}

impl AccountBackend for LiveAccount {
    fn screen(&self) -> AccountScreen {
        self.shared
            .screen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn act(&self, action: AccountAction) {
        self.send(Message::Account(action));
    }

    fn set_wake(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        // Text-mode notes' news reaches the windows the same way.
        self.shared.text.set_window_wake(wake.clone());
        *self
            .shared
            .wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(wake);
    }
}

impl FolderSyncBackend for LiveAccount {
    fn screen(&self) -> FolderSyncScreen {
        self.shared
            .folder
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn attention(&self) -> Option<String> {
        self.shared
            .folder
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .attention
            .clone()
    }

    fn waiting(&self) -> std::collections::BTreeSet<String> {
        self.shared
            .folder
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .waiting
            .clone()
    }

    fn act(&self, action: FolderSyncAction) {
        let mut shown = self
            .shared
            .folder
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        shown.busy = true;
        shown.deleting_synced_copy = matches!(action, FolderSyncAction::DeleteSyncedCopy);
        drop(shown);
        self.send(Message::Folder(action));
    }

    fn set_wake(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        AccountBackend::set_wake(self, wake);
    }

    fn text_bridge(&self) -> Option<Arc<crate::text_bridge::TextBridge>> {
        Some(self.shared.text.clone())
    }

    fn lease_site(&self) -> Option<crate::LeaseSite> {
        self.shared
            .lease_site
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn run_blob_site(&self) -> Option<crate::RunBlobSite> {
        self.shared
            .run_blob_site
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn attach(&self, engine: Option<Arc<local_core::WorkspaceEngine>>) {
        self.send(Message::Attach(engine));
    }
}

impl ShareBackend for LiveAccount {
    fn screen(&self) -> ShareScreen {
        self.shared
            .share
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .screen
            .clone()
    }

    /// Close takes the dialog away at once, so what you type next reaches
    /// the note even while the backend's thread is busy, and no action
    /// from before brings the dialog back.
    fn act(&self, action: ShareAction) {
        let mut shown = self
            .shared
            .share
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        shown.latest += 1;
        let number = shown.latest;
        match action {
            ShareAction::Close => {
                shown.closed = number;
                shown.screen = ShareScreen::default();
            }
            ShareAction::Copied => {}
            _ => shown.screen.busy = true,
        }
        // Sent under the lock, so the thread takes the actions in the order
        // of their numbers.
        self.send(Message::Share(number, action));
    }

    fn set_wake(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        AccountBackend::set_wake(self, wake);
    }
}

impl MembersBackend for LiveAccount {
    fn screen(&self) -> MembersScreen {
        self.shared
            .members
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn act(&self, action: MembersAction) {
        if !matches!(action, MembersAction::Copied) {
            self.shared
                .members
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .busy = true;
        }
        self.send(Message::Members(action));
    }

    fn set_wake(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        AccountBackend::set_wake(self, wake);
    }
}

/// What a browser sign-in is for.
enum Purpose {
    /// Signing this computer in as a device of your account.
    Join,
    /// Recovering your account with this kit (§12).
    Recover(Box<KitPayload>),
    /// Starting a new chain after an email check (§7).
    Reset,
}

/// Why a reset owner's Set up sync again stops at the server (§14).
const ANOTHER_MANAGER: &str = "Ask another owner or admin to accept your reset.";

/// The next try at a server the stored device couldn't reach.
#[derive(Clone, Copy)]
struct Reconnect {
    at: Instant,
    /// How long this try waited.
    wait: Duration,
}

impl Reconnect {
    /// The try after `earlier`, or the first.
    fn after(earlier: Option<Reconnect>) -> Self {
        let wait = earlier.map_or(RECONNECT_FIRST, |try_| (try_.wait * 2).min(RECONNECT_MOST));
        Self {
            at: Instant::now() + wait,
            wait,
        }
    }
}

/// A reset under way: a new card, enrolled, that waits for the emailed
/// code.
struct Resetting {
    client: crate::sync::SyncClient,
    keys: sync_key_envelope::v2::DeviceKeys,
    token: String,
    account: Id,
}

/// A reset whose new device signed in, and has yet to enroll its keys and
/// ask for the emailed code. The sign-in can't be had again, so a server
/// it couldn't reach leaves this for the next poll.
struct ResetSetup {
    signed_in: SignedIn,
    keys: sync_key_envelope::v2::DeviceKeys,
}

/// A recovery with `kit`, after its sign-in's grant. The grant can't be had
/// again, so a server it couldn't reach leaves this for the next poll.
struct RecoverySetup {
    signed_in: SignedIn,
    kit: KitPayload,
}

/// A sign-in that joins this computer to the account, after its grant. The
/// grant can't be had again, so a server it couldn't reach leaves this for
/// the next poll, which goes on with the same keys and posts the same
/// approval request.
struct JoinSetup {
    signed_in: SignedIn,
    /// The device this computer held for the server before the sign-in.
    before: Option<Id>,
    /// The nonce of the approval request it posts, when it needs one.
    nonce: sync_protocol::types::Key,
}

struct PendingSignIn {
    grant: DeviceSignIn,
    next_poll: Instant,
    purpose: Purpose,
}

struct Waiting {
    candidate: Candidate,
    heads: KeptHeads,
}

/// An invitation you opened (§11). The link's secret stays in memory and
/// leaves with this; after a restart you paste the link again.
struct Invited {
    link: InvitationLink,
    opened: OpenedInvitation,
    /// You accepted, and the device waits for its account to do it.
    accepting: bool,
    /// The nonce of the approval request the acceptance posts. A server it
    /// couldn't reach leaves the acceptance for the next poll, which posts
    /// the same request.
    nonce: sync_protocol::types::Key,
    candidate: Option<InvitedCandidate>,
}

/// Where a refresh of the account stands. Its many requests run in parts of
/// a few, so what you write goes out between two of them.
#[derive(Default)]
enum Refreshing {
    #[default]
    Idle,
    /// The devices are listed.
    Listed(DeviceList),
    /// The workspaces and the devices that wait are too.
    Opened(DeviceList, Vec<AccountWorkspace>),
    /// The account shows. The key upkeep of the workspace at `index` is
    /// next, and `tasks` wait in the ones before.
    Upkeep {
        index: usize,
        step: UpkeepStep,
        tasks: Vec<(crate::sync::upkeep::Task, std::ops::Range<Duration>)>,
    },
}

/// What the key upkeep of one workspace does next.
#[derive(Clone, Copy)]
enum UpkeepStep {
    Policy,
    Keys,
    Tasks,
}

struct Driver {
    shared: Arc<Shared>,
    app_data: PathBuf,
    store: Secrets,
    open_browser: OpenBrowser,
    device_name: DeviceNameProvider,
    /// Verified and cached device names for active, pending, and recently
    /// removed devices of this account.
    device_names: BTreeMap<Id, String>,
    server: String,
    sign_in_again: bool,
    sign_in: Option<PendingSignIn>,
    candidate: Option<Waiting>,
    service: Option<SyncService>,
    workspaces: Vec<RemoteWorkspace>,
    requests: Vec<PendingDevice>,
    offer: Option<OutstandingOffer>,
    recovery: Option<Recovery>,
    last_refresh: Option<Instant>,
    refreshing: Refreshing,
    /// When the last part of a refresh, or of the Members section's, ended.
    last_part: Option<Instant>,
    /// Whether the last part was the Members section's. It and the account
    /// take turns, so a refresh on a slow connection never keeps the
    /// section waiting.
    members_last: bool,
    upkeep: Upkeep,
    /// The open workspace's sync.
    folder: Folder,
    /// The share dialog.
    sharing: Sharing,
    /// The Members section.
    membership: Membership,
    /// The invitation you opened.
    invited: Option<Invited>,
    /// The reset that signed in and sets up its device.
    reset_setup: Option<ResetSetup>,
    /// The reset that waits for its emailed code.
    reset: Option<Resetting>,
    /// The sign-in that joins this computer, between its grant and its end.
    join_setup: Option<JoinSetup>,
    /// The recovery that signed in and has yet to show its review.
    recovery_setup: Option<RecoverySetup>,
    /// The device a reset on this computer retired.
    retired: Option<Id>,
    /// The workspaces that have yet to accept your reset.
    reset_waits: Vec<InvitedCandidate>,
    /// Members' reset requests in the attached workspace.
    reset_requests: Vec<crate::sync::joining::InvitedRequest>,
    /// Accounts whose current chain isn't one this device keeps, each with
    /// the new fingerprint (§7).
    changed_chains: Vec<(Id, sync_protocol::types::Digest)>,
    /// The offer of the acceptance in progress.
    accepting: Option<OutstandingOffer>,
    /// Workspaces of the account that write and judge nothing for now: a
    /// restore stopped them, or they have yet to compare (§14). The key
    /// upkeep and the changes this backend signs leave them out.
    held_out: BTreeSet<Id>,
    /// The workspaces your account owns, as the server lists them, which
    /// may offer Set up sync again after a reset (§14).
    owned: BTreeSet<Id>,
    /// The workspace you joined, which waits for a folder.
    joined: Option<Id>,
    /// The workspace that downloads and its folder, once the windows show
    /// that folder.
    download: Option<(Id, PathBuf)>,
    /// Workspaces of the account that didn't open, which no list tries
    /// again until the next connect.
    unopened: BTreeSet<Id>,
    /// While the stored device waits for its server, the next try.
    reconnect: Option<Reconnect>,
    /// How far tests moved the clock of waiting requests.
    request_clock_ahead: Duration,
    /// The account's plan as the server last reported it (§20).
    plan: Option<sync_protocol::messages::AccountResponse>,
    /// The way the open workspace's runs reach their leases, kept while
    /// the server and session stay the same.
    leases: Option<Arc<crate::sync::leases::ServerLeases>>,
    /// The way run blobs and browser state travel, kept while the server
    /// and session stay the same.
    run_blobs: Option<Arc<crate::sync::run_blobs::ServerRunBlobs>>,
}

/// What a failed action tells you.
/// What the screen says when the server answers `device_removed` but the
/// account chain shows no such removal (§7).
pub const UNVERIFIED_REMOVAL: &str = "The server says this computer was removed, but your device list disagrees. Sync stopped, and this computer keeps its keys.";

fn message(error: &SyncError) -> String {
    match error {
        SyncError::Check("sync_restore_lost") => {
            "The server was restored from a backup that lacks this kit's devices. Reset your devices to go on."
                .into()
        }
        SyncError::Refused { code, .. } if code == "reset_code_invalid" => {
            "That code didn't work. Check it, or ask for a new one."
                .into()
        }
        SyncError::Check("sync_recovery_kit_invalid") => {
            "The secret doesn't open this kit. Check both and try again."
                .into()
        }
        SyncError::Refused { code, .. } if code == "offer_expired" => {
            "The approval timed out after 10 minutes. Start again from the new device."
                .into()
        }
        SyncError::Check("sync_approval_mismatch") => {
            "Another offer stopped the approval. Start again from one of your devices."
                .into()
        }
        other => problem_text(other),
    }
}

/// What the device list says about `alert`, naming devices with `names`
/// (verified/cached real names only, never raw hex codes or untrusted names).
pub(crate) fn alert_text(alert: &DeviceAlert, names: &BTreeMap<Id, String>) -> String {
    let name_of = |id: &Id| names.get(id).map(String::as_str);
    match alert {
        DeviceAlert::UnknownCard { .. } => {
            "An unapproved device signed in to your account.".to_owned()
        }
        DeviceAlert::UnverifiedWorkspace { workspace, .. } => format!(
            "Noura can't verify workspace {}, so it doesn't sync here.",
            short_id(workspace)
        ),
        DeviceAlert::Link {
            kind,
            signer,
            card,
            recovery,
            ..
        } => {
            let target = (!*recovery).then(|| name_of(&card.device)).flatten();
            link_sentence(name_of(signer), kind, target)
        }
        DeviceAlert::PolicyChange {
            workspace,
            revision,
            kind,
            signer,
        } => policy_change_sentence(name_of(signer), kind, &short_id(workspace), *revision),
    }
}

/// What a recovery shows you before it goes on (§12, step 3): the changes
/// since the kit with their signers, the members of each workspace the kit
/// doesn't list, the workspaces it couldn't verify, and your other devices.
pub(crate) fn recovery_view(account: Id, review: &RecoveryReview) -> RecoveryView {
    let member = |id: &Id| {
        if *id == account {
            "your account".to_owned()
        } else {
            format!("account {}", short_id(id))
        }
    };
    let disambig_input: Vec<(Id, u64, Option<&str>)> = review
        .devices
        .iter()
        .enumerate()
        .map(|(index, card)| {
            (
                card.device,
                index as u64,
                review.device_names.get(&card.device).map(String::as_str),
            )
        })
        .collect();
    let dup = crate::sync::device_names::disambiguate_active_devices(&disambig_input);
    RecoveryView {
        changes: review
            .links
            .iter()
            .map(|l| {
                link_sentence(
                    review.device_names.get(&l.signer).map(String::as_str),
                    l.kind,
                    None,
                )
            })
            .chain(review.changes.iter().map(|c| {
                policy_change_sentence(
                    review.device_names.get(&c.signer).map(String::as_str),
                    c.kind,
                    &short_id(&c.workspace),
                    c.revision,
                )
            }))
            .collect(),
        members: review
            .members
            .iter()
            .map(|(workspace, members)| {
                format!(
                    "Workspace {} has these members: {}.",
                    short_id(workspace),
                    members.iter().map(member).collect::<Vec<_>>().join(", ")
                )
            })
            .collect(),
        unverified: review
            .unverified
            .iter()
            .map(|(workspace, code)| match *code {
                "sync_restore_lost" => format!(
                    "The server lost workspace {}, so recovery leaves it out. An owner can set it up again.",
                    short_id(workspace)
                ),
                _ => format!(
                    "Noura couldn't verify workspace {}, so the recovery leaves it out.",
                    short_id(workspace)
                ),
            })
            .collect(),
        devices: review
            .devices
            .iter()
            .map(|c| {
                let label = match (
                    review.device_names.get(&c.device).map(String::as_str),
                    dup.get(&c.device).copied().flatten(),
                ) {
                    (Some(name), Some(index)) => format!("{name} ({index})"),
                    (Some(name), None) => name.to_owned(),
                    (None, Some(index)) => format!("Device ({index})"),
                    (None, None) => "Device".to_owned(),
                };
                (c.device, label)
            })
            .collect(),
        keep: BTreeSet::new(),
    }
}

/// The members a recovery found added after the kit's heads, one line each
/// (§12).
pub(crate) fn added_member_lines(added: &[(Id, Id)]) -> Vec<String> {
    added
        .iter()
        .map(|(workspace, member)| {
            format!(
                "Account {} joined workspace {} after you exported the kit.",
                short_id(member),
                short_id(workspace)
            )
        })
        .collect()
}

impl Driver {
    /// Handles messages and runs the rounds. Once the app lets go of the
    /// account, the last words go to the disk before anything else that
    /// waits, and `says` hears of it.
    fn run(mut self, actions: Receiver<Message>, says: Sender<()>) {
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            self.shared.update(|screen| {
                screen.problem = Some("Sync couldn't start on this computer.".into());
            });
            return;
        };
        let mut work = Work {
            runtime,
            leaving: self.shared.leaving.subscribe(),
            dropped: false,
        };
        let mut says = Some(says);
        work.run(Box::pin(self.resume()));
        loop {
            if work.is_leaving() {
                self.last_turn(&mut work, &mut says);
            }
            // What was dropped or failed halfway can't go on, and the process
            // ends.
            if work.dropped {
                return;
            }
            // While a note is open, its edits and cursors can't wait a tick,
            // and neither can catch-up work or what the realtime channel brings.
            let wait = if self.folder.followed()
                || (self.service.is_some() && self.folder.needs_round())
            {
                LIVE_WAIT
            } else if self.folder.text_active() || self.shared.text.has_work() {
                TEXT_WAIT
            } else if !matches!(self.refreshing, Refreshing::Idle) {
                PART_GAP
            } else {
                TICK
            };
            self.shared.yield_transfer.store(false, Ordering::Relaxed);
            match actions.recv_timeout(wait) {
                Ok(Message::Account(action)) => {
                    work.run(Box::pin(self.handle(action)));
                }
                Ok(Message::Folder(action)) => {
                    work.run(Box::pin(async {
                        let ok = Box::pin(self.folder.act(
                            action,
                            self.service.as_mut(),
                            &self.app_data,
                        ))
                        .await;
                        if self.folder.take_session_ended() {
                            self.session_ended();
                        }
                        if self.folder.take_reset_wanted() {
                            Box::pin(self.handle(AccountAction::StartReset)).await;
                        }
                        // What you answered goes out in the next round, rather
                        // than at the minute's pull.
                        if ok {
                            self.shared.interrupt.notify_one();
                        }
                    }));
                }
                Ok(Message::Share(number, action)) => {
                    self.sharing.reaching = self.reconnect.is_some();
                    work.run(Box::pin(self.sharing.act(
                        action,
                        self.service.as_mut(),
                        &mut self.folder,
                        &self.app_data,
                    )));
                    self.shared.show_share(number, self.sharing.screen.clone());
                }
                Ok(Message::Members(action)) => {
                    self.membership.reaching = self.reconnect.is_some();
                    work.run(Box::pin(self.membership.act(
                        action,
                        self.service.as_mut(),
                        &mut self.folder,
                        &self.app_data,
                    )));
                    self.shared.show_members(self.membership.screen.clone());
                }
                #[cfg(feature = "test-hooks")]
                Ok(Message::MoveRequestClock(by)) => self.request_clock_ahead += by,
                #[cfg(feature = "test-hooks")]
                Ok(Message::RefreshNow(done)) => {
                    self.last_refresh = None;
                    self.refreshing = Refreshing::Idle;
                    self.last_part = None;
                    work.run(Box::pin(self.tick()));
                    while !matches!(self.refreshing, Refreshing::Idle) && !work.dropped {
                        self.last_part = None;
                        work.run(Box::pin(self.tick()));
                    }
                    let _ = done.send(());
                }
                Ok(Message::Attach(engine)) => {
                    self.folder
                        .attach(engine, self.service.as_ref(), &self.store, &self.app_data);
                    self.show_reset_waits();
                }
                Ok(Message::SaveTyping(says)) => {
                    // Words typed from here on need a save of their own.
                    self.shared.waiting_save().take();
                    says.send_replace(Some(self.folder.sign_typing()));
                }
                // The last turn took it.
                Err(RecvTimeoutError::Timeout) | Ok(Message::TextWork) if work.is_leaving() => {}
                Err(RecvTimeoutError::Timeout) | Ok(Message::TextWork) => {
                    // One part at a time, the account's or the section's.
                    let asked = (self.membership.waits() || !self.members_last)
                        && work.run(Box::pin(self.members_part())).unwrap_or_default();
                    let part = self.last_part;
                    work.run(Box::pin(self.tick()));
                    if !asked && self.last_part == part {
                        work.run(Box::pin(self.members_part()));
                    }
                    self.shared.show_members(self.membership.screen.clone());
                    self.folder
                        .set_waiting_approvals(self.membership.requests(), self.requests.len());
                    // The pull waits only while nothing else here polls.
                    let long = self.folder.waits()
                        && self.sign_in.is_none()
                        && self.candidate.is_none()
                        && self.offer.is_none()
                        && self.accepting.is_none()
                        && self.reset_waits.is_empty()
                        && self.recovery.is_none()
                        && self.invited.is_none()
                        && self.download.is_none()
                        && !self.membership.waits();
                    let until = long.then(|| self.next_part());
                    work.run(Box::pin(self.folder.round(
                        self.service.as_mut(),
                        &self.store,
                        &self.app_data,
                        until,
                        &self.shared.interrupt,
                        &self.shared.text,
                    )));
                    if self.folder.take_session_ended() {
                        self.session_ended();
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    self.last_turn(&mut work, &mut says);
                    return;
                }
            }
            let site = self.lease_site();
            *self
                .shared
                .lease_site
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = site;
            let blob_site = self.run_blob_site();
            *self
                .shared
                .run_blob_site
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = blob_site;
            self.shared.show_folder(
                self.folder
                    .screen(self.service.is_some(), self.reconnect.is_some()),
            );
        }
    }

    /// Saves what you typed last, once, and says so. Nothing may save sync's
    /// state after a turn that failed.
    fn last_turn(&mut self, work: &mut Work, says: &mut Option<Sender<()>>) {
        if let Some(says) = says.take() {
            let saved = if work.dropped {
                self.folder.save_typing_of_dropped_round()
            } else {
                self.folder.save_typing()
            };
            if !saved {
                tracing::error!("words you typed last may not be on disk");
                work.dropped = true;
            }
            let _ = says.send(());
        }
    }

    /// Where the open workspace's runs take their leases: its sync, as
    /// this device's session reaches it, or none while it doesn't sync.
    fn lease_site(&mut self) -> Option<crate::LeaseSite> {
        let service = self.service.as_mut()?;
        let credentials = service.credentials().clone();
        let base = service.client().base().to_owned();
        let sync = self.folder.sync_mut()?;
        let workspace = sync.workspace();
        let mut devices = sync.account_devices(&credentials.account);
        if devices.is_empty()
            && let Some(remote) = self.workspaces.iter().find(|r| r.workspace == workspace)
        {
            let snapshot = remote.policy().head_snapshot();
            devices = snapshot
                .devices
                .iter()
                .filter(|(device, _)| {
                    snapshot.account_of(device).as_ref() == Some(&credentials.account)
                })
                .map(|(device, active)| (*device, active.card.signing_public))
                .collect();
        }
        let leases = match &self.leases {
            Some(leases) if leases.serves(&base, &credentials.session_token) => leases.clone(),
            _ => {
                let leases =
                    crate::sync::leases::ServerLeases::new(&base, &credentials.session_token)
                        .ok()?;
                self.leases = Some(leases.clone());
                leases
            }
        };
        Some(crate::LeaseSite {
            workspace,
            account: credentials.account,
            keys: credentials.keys,
            devices,
            transport: leases,
        })
    }

    /// Where the open workspace's run blobs and browser state go: its sync,
    /// as this device's session reaches it, or none while it doesn't sync.
    fn run_blob_site(&mut self) -> Option<crate::RunBlobSite> {
        let service = self.service.as_mut()?;
        let credentials = service.credentials().clone();
        let base = service.client().base().to_owned();
        let sync = self.folder.sync_mut()?;
        let workspace = sync.workspace();
        let cards = sync.account_cards(&credentials.account);
        let blobs = match &self.run_blobs {
            Some(blobs) if blobs.serves(&base, &credentials.session_token) => blobs.clone(),
            _ => {
                let blobs = crate::sync::run_blobs::ServerRunBlobs::new(
                    &base,
                    &credentials.session_token,
                    &self.app_data,
                )
                .ok()?;
                self.run_blobs = Some(blobs.clone());
                blobs
            }
        };
        Some(crate::RunBlobSite {
            workspace,
            account: credentials.account,
            keys: credentials.keys,
            cards,
            transport: blobs,
        })
    }

    /// The labels the signed-in screen gives the account's devices, by ID.
    fn keep_labels(&self) -> BTreeMap<Id, String> {
        let screen = self
            .shared
            .screen
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match &screen.phase {
            AccountPhase::SignedIn(view) => view
                .devices
                .iter()
                .map(|device| (device.device, device.title()))
                .collect(),
            _ => BTreeMap::new(),
        }
    }

    /// Lets go of everything that ran on the service, so nothing goes on
    /// under old credentials: the folder's sync, its realtime channel, the
    /// open approvals and the lists the screens showed.
    fn drop_service(&mut self) {
        self.service = None;
        self.device_names.clear();
        self.workspaces.clear();
        self.requests.clear();
        self.reset_requests.clear();
        self.offer = None;
        self.accepting = None;
        self.download = None;
        self.unopened.clear();
        self.membership = Membership::default();
        self.folder.after_reset(&[], &self.app_data);
    }

    /// The server stopped taking this computer's session, as a restore can
    /// do while the app runs: the device keeps its keys, and the signed-out
    /// screen offers the way back.
    fn session_ended(&mut self) {
        tracing::warn!("the sync server ended this computer's session");
        self.drop_service();
        self.shared.update(|screen| {
            screen.busy = false;
            screen.can_retry = false;
            screen.reconnecting = false;
            screen.problem = Some(super::SESSION_ENDED.to_owned());
            screen.phase = AccountPhase::SignedOut;
        });
    }

    fn fail(&self, error: &SyncError) {
        let text = message(error);
        tracing::warn!(kind = ?error.code(), "a sync account action failed");
        self.shared.update(|screen| {
            screen.busy = false;
            screen.problem = Some(text);
        });
    }

    /// Clears the problem a server that couldn't be reached left, once it
    /// answers again.
    fn reachable(&self) {
        let unreachable = message(&SyncError::Network(String::new()));
        self.shared.update(|screen| {
            if screen.problem.as_deref() == Some(unreachable.as_str()) {
                screen.problem = None;
            }
        });
    }

    fn remember(&self) {
        let bytes = serde_json::to_vec(&Remembered {
            server: self.server.clone(),
            sign_in_again: self.sign_in_again,
        })
        .unwrap_or_default();
        let _ = std::fs::create_dir_all(&self.app_data);
        let _ = std::fs::write(self.app_data.join(ACCOUNT_FILE), bytes);
    }

    fn state_dir(&self, device: &Id) -> PathBuf {
        self.app_data.join("sync").join(device.to_hex())
    }

    /// Connects the device the credential store holds for the remembered
    /// server, if it joined its chain. When it can't, the screen offers to
    /// try again, and signing in again binds a new session to the same
    /// card (§7).
    async fn resume(&mut self) {
        let earlier = self.reconnect.take();
        self.shared.update(|screen| {
            screen.can_retry = false;
            screen.offline = false;
            screen.reconnecting = false;
        });
        if self.server.is_empty() {
            return;
        }
        let stored = match StoredDevice::load(&*self.store, &self.server) {
            Ok(Some(stored)) => stored,
            Ok(None) => {
                self.note_sign_in_again();
                return;
            }
            Err(error) => return self.fail(&error),
        };
        match stored.credentials() {
            Ok(Some(credentials)) => {
                self.shared.update(|screen| screen.offline = true);
                let connected = self.connect(credentials).await;
                self.shared.update(|screen| {
                    screen.offline = matches!(connected, Err(SyncError::Network(_)));
                });
                if let Err(error) = connected {
                    let text = message(&error);
                    tracing::warn!(kind = ?error.code(), "the sync account didn't connect");
                    let reconnecting = matches!(error, SyncError::Network(_));
                    self.reconnect = reconnecting.then(|| Reconnect::after(earlier));
                    self.shared.update(|screen| {
                        screen.busy = false;
                        screen.problem = Some(text);
                        screen.can_retry = true;
                        screen.reconnecting = reconnecting;
                    });
                }
            }
            _ => self.fail(&SyncError::Invalid(
                "This device wasn't approved. Sign in again.".into(),
            )),
        }
    }

    /// Connects the sync service, opens the workspaces and shows the
    /// account; nothing stays connected when a step fails.
    async fn connect(&mut self, credentials: DeviceCredentials) -> Result<(), SyncError> {
        let state = self.state_dir(&credentials.keys.device());
        // Heads a rolled-back folder left rebuild from the workspaces' logs
        // (§15), so sync goes on.
        let service =
            SyncService::connect_keeping(&self.server, credentials, &state, self.store.clone())
                .await?;
        self.service = Some(service);
        let connected = match self.open_workspaces().await {
            Ok(()) => self.refresh().await,
            Err(SyncError::Refused { code, detail, .. }) if code == "device_removed" => {
                self.removed(detail).await
            }
            Err(error) => Err(error),
        };
        if let Err(error) = connected {
            let own_stop = self
                .service
                .as_ref()
                .is_some_and(|service| service.kept_heads().stopped([]).is_some());
            self.drop_service();
            if !own_stop {
                return Err(error);
            }
            // Your own chain stops every workspace, so the way back can't
            // wait for a folder (§14).
            tracing::warn!(kind = ?error.code(), "this account's chain stopped sync");
            self.shared.update(|screen| {
                screen.busy = false;
                screen.can_retry = true;
                screen.phase = AccountPhase::ChainStopped;
            });
            return Ok(());
        }
        self.wait_for_resets().await;
        self.reconnect = None;
        self.clear_sign_in_again();
        self.shared.update(|screen| screen.reconnecting = false);
        self.reachable();
        Ok(())
    }

    /// Show "Sign in to sync again." when migration or the stored device
    /// says this profile lost its old sync device.
    fn note_sign_in_again(&mut self) {
        let lost = self.store.migration_sync_lost()
            || std::fs::read(self.app_data.join(ACCOUNT_FILE))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Remembered>(&bytes).ok())
                .is_some_and(|remembered| remembered.sign_in_again);
        if lost {
            self.sign_in_again = true;
            self.shared.update(|screen| {
                if matches!(screen.phase, AccountPhase::SignedOut) && screen.problem.is_none() {
                    screen.problem = Some(SIGN_IN_AGAIN.to_owned());
                }
            });
        }
    }

    fn clear_sign_in_again(&mut self) {
        if self.sign_in_again {
            self.sign_in_again = false;
            self.remember();
        }
    }

    async fn open_workspaces(&mut self) -> Result<(), SyncError> {
        let Some(service) = self.service.as_mut() else {
            return Ok(());
        };
        let listed = service.client().workspaces().await?;
        let mut workspaces = Vec::new();
        let mut held = BTreeSet::new();
        let mut unopened = BTreeSet::new();
        self.owned.clear();
        for workspace in listed.workspaces.iter() {
            if workspace.role == sync_protocol::records::Role::Owner {
                self.owned.insert(workspace.workspace);
            }
            // Nothing judges a chain here until the folder has compared.
            if service.workspace_held(workspace.workspace) {
                held.insert(workspace.workspace);
            } else if let Ok(remote) = service.open_workspace(workspace.workspace).await {
                workspaces.push(remote);
            } else {
                unopened.insert(workspace.workspace);
            }
        }
        self.workspaces = workspaces;
        self.held_out = held;
        self.unopened = unopened;
        Ok(())
    }

    /// Lists the account's workspaces again, opening any that another
    /// device added, for the account screen and for an empty folder.
    async fn list_workspaces(&mut self) -> Vec<AccountWorkspace> {
        let Some(service) = self.service.as_mut() else {
            return Vec::new();
        };
        let Ok(listed) = service.client().workspaces().await else {
            return Vec::new();
        };
        let registry = Registry::open(&self.app_data).ok();
        let (server, account) = (
            service.client().base().to_owned(),
            service.credentials().account,
        );
        let mut rows = Vec::new();
        for info in listed.workspaces.0 {
            let workspace = info.workspace;
            let known = self.workspaces.iter().any(|r| r.workspace == workspace)
                || self.held_out.contains(&workspace)
                || self.unopened.contains(&workspace)
                || self.reset_waits.iter().any(|c| c.workspace() == workspace);
            if !known {
                if service.workspace_held(workspace) {
                    self.held_out.insert(workspace);
                } else {
                    match service.open_workspace(workspace).await {
                        Ok(remote) => self.workspaces.push(remote),
                        Err(_) => {
                            self.unopened.insert(workspace);
                        }
                    }
                }
            }
            let Some(remote) = self.workspaces.iter().find(|r| r.workspace == workspace) else {
                continue;
            };
            let name = info
                .profile
                .and_then(|profile| check_profile(remote, &profile.0, None).ok())
                .unwrap_or_else(|| super::unnamed_workspace(&workspace));
            let folder = registry
                .as_ref()
                .and_then(|registry| registry.of_workspace(&server, &account, &workspace))
                .filter(|entry| entry.folder.exists() && !entry.is_replaced())
                .map(|entry| entry.folder.clone());
            rows.push(AccountWorkspace {
                workspace,
                name,
                folder,
            });
        }
        rows
    }

    /// Takes out each workspace a hold reached, and opens each whose hold
    /// ended, so nothing here writes in a stopped workspace (§14).
    async fn settle_workspaces(&mut self) {
        let Some(service) = self.service.as_mut() else {
            return;
        };
        let (held, kept) = std::mem::take(&mut self.workspaces)
            .into_iter()
            .partition::<Vec<_>, _>(|remote| service.workspace_held(remote.workspace));
        self.workspaces = kept;
        self.held_out.extend(held.iter().map(|r| r.workspace));
        for workspace in self.held_out.clone() {
            if service.workspace_held(workspace) {
                continue;
            }
            match service.open_workspace(workspace).await {
                Ok(remote) => {
                    self.held_out.remove(&workspace);
                    self.workspaces.push(remote);
                }
                Err(error) => {
                    tracing::warn!(kind = ?error.code(), "a workspace didn't open after its hold");
                }
            }
        }
    }

    /// Finds the workspaces that have yet to accept your reset, as each
    /// connect does, so the wait survives a restart and any device of the
    /// new chain can carry it: a workspace that lists your account and
    /// didn't open may take a reset request, and the server decides (§7).
    async fn wait_for_resets(&mut self) {
        let Some(service) = self.service.as_mut() else {
            return;
        };
        let Ok(listed) = service.client().workspaces().await else {
            return;
        };
        let mut waits = std::mem::take(&mut self.reset_waits);
        for workspace in listed.workspaces.iter().map(|w| w.workspace) {
            let opened = self.workspaces.iter().any(|r| r.workspace == workspace);
            let waiting = waits.iter().any(|c| c.workspace() == workspace);
            if opened || waiting || self.held_out.contains(&workspace) {
                continue;
            }
            match service.request_reset_approval(workspace).await {
                Ok(mut candidate) => {
                    candidate.posted_at(Instant::now() + self.request_clock_ahead);
                    waits.push(candidate);
                }
                Err(error) => {
                    tracing::debug!(kind = ?error.code(), "no reset request for a workspace");
                }
            }
        }
        self.reset_waits = waits;
        self.show_reset_waits();
    }

    /// Shows the workspaces that wait and holds the open folder when it's
    /// one of them. A folder that opens later comes here too, so what it
    /// offers doesn't depend on which folder was open at the reset.
    fn show_reset_waits(&mut self) {
        let waits: Vec<Id> = self.reset_waits.iter().map(|c| c.workspace()).collect();
        self.folder.hold_for_reset(&waits, &self.app_data);
        let here = self.folder.workspace_of_folder(&self.app_data);
        let lines: Vec<_> = self
            .reset_waits
            .iter()
            .map(|candidate| crate::account::ResetWait {
                workspace: short_id(&candidate.workspace()),
                code: candidate.code(),
                confirmed: candidate.confirmed(),
                set_up_again: self.owned.contains(&candidate.workspace())
                    && here == Some(candidate.workspace()),
            })
            .collect();
        let shown = self.service.as_ref().and_then(|service| {
            (!lines.is_empty()).then(|| fingerprint(&service.credentials().reference_head.genesis))
        });
        self.signed_in(|view| {
            view.reset_waits = lines;
            if shown.is_some() {
                view.reset_fingerprint = shown;
            }
        });
    }

    /// Answers `device_removed` (§7): only a removal that the account
    /// chain confirms stops sync and shows who removed this computer. A
    /// forged answer keeps the account and shows the failed check.
    async fn removed(&mut self, detail: Option<Vec<u8>>) -> Result<(), SyncError> {
        let Some(service) = self.service.as_mut() else {
            return Ok(());
        };
        if let Some(new) = service.retired_by_reset(detail.as_deref()).await? {
            self.drop_service();
            self.shared.update(|screen| {
                screen.busy = false;
                screen.can_retry = false;
                screen.offline = false;
                screen.phase = AccountPhase::Retired {
                    fingerprint: fingerprint(&new),
                };
            });
            return Ok(());
        }
        let by = match service.verify_removal(detail.as_deref()).await {
            Ok(by) => fingerprint(&by.signer_fingerprint),
            Err(error @ SyncError::Check(_)) => {
                tracing::warn!(kind = ?error.code(), "a device_removed answer didn't verify");
                return Err(SyncError::Invalid(UNVERIFIED_REMOVAL.into()));
            }
            Err(error) => return Err(error),
        };
        self.drop_service();
        self.shared.update(|screen| {
            screen.busy = false;
            screen.can_retry = false;
            screen.offline = false;
            screen.phase = AccountPhase::Removed { by };
        });
        Ok(())
    }

    /// Reads the device list and the requests again and shows them.
    async fn refresh(&mut self) -> Result<(), SyncError> {
        self.refreshing = Refreshing::Idle;
        loop {
            self.refresh_part().await?;
            if matches!(
                self.refreshing,
                Refreshing::Idle | Refreshing::Upkeep { .. }
            ) {
                self.refreshing = Refreshing::Idle;
                return Ok(());
            }
        }
    }

    /// The next part of the Members section's work, if it's time for one.
    /// The code of an approval you wait for never waits itself. Returns
    /// whether it asked the server.
    async fn members_part(&mut self) -> bool {
        let waits = self.membership.waits();
        if !waits && !self.part_due() {
            return false;
        }
        let every = self.refresh_every();
        let asked = self
            .membership
            .tick(
                self.service.as_mut(),
                &mut self.folder,
                &self.app_data,
                every,
            )
            .await;
        if asked && !waits {
            self.last_part = Some(Instant::now());
            self.members_last = true;
        }
        asked
    }

    /// Whether the next part of a refresh may run: changes had their time
    /// since the last one.
    fn part_due(&self) -> bool {
        self.last_part
            .is_none_or(|at| at.elapsed() >= self.part_gap())
    }

    fn part_gap(&self) -> Duration {
        if self.folder.busy(BUSY_FOR) {
            PART_GAP_BUSY
        } else {
            PART_GAP
        }
    }

    /// When this thread has a part of a refresh to run again.
    fn next_part(&self) -> Instant {
        let listing = self.membership.next_listing(self.refresh_every());
        let refresh = if matches!(self.refreshing, Refreshing::Idle) {
            self.last_refresh
                .map_or_else(Instant::now, |at| at + self.refresh_every())
        } else {
            Instant::now()
        };
        let gap = self
            .last_part
            .map_or_else(Instant::now, |at| at + self.part_gap());
        listing.min(refresh).max(gap)
    }

    fn refresh_every(&self) -> Duration {
        if self.folder.busy(BUSY_FOR) {
            REFRESH_BUSY
        } else {
            REFRESH_EVERY
        }
    }

    /// The next part of a refresh: a few requests.
    async fn refresh_part(&mut self) -> Result<(), SyncError> {
        match std::mem::take(&mut self.refreshing) {
            Refreshing::Idle => {
                self.last_refresh = Some(Instant::now());
                self.settle_workspaces().await;
                let Some(service) = self.service.as_mut() else {
                    return Ok(());
                };
                let list = match service.device_list(&self.workspaces).await {
                    Ok(list) => list,
                    Err(SyncError::Refused { code, detail, .. }) if code == "device_removed" => {
                        return self.removed(detail).await;
                    }
                    Err(error) => return Err(error),
                };
                self.refreshing = Refreshing::Listed(list);
            }
            Refreshing::Listed(list) => {
                let Some(service) = self.service.as_mut() else {
                    return Ok(());
                };
                self.requests = service.pending_devices().await.unwrap_or_default();
                let account_workspaces = self.list_workspaces().await;
                self.folder.set_on_account(
                    account_workspaces
                        .iter()
                        .filter(|row| row.folder.is_none())
                        .map(|row| (row.workspace, row.name.clone()))
                        .collect(),
                );
                self.refreshing = Refreshing::Opened(list, account_workspaces);
            }
            Refreshing::Opened(list, account_workspaces) => {
                self.show_account(list, account_workspaces).await?;
                self.refreshing = Refreshing::Upkeep {
                    index: 0,
                    step: UpkeepStep::Policy,
                    tasks: Vec::new(),
                };
            }
            Refreshing::Upkeep { index, step, tasks } => {
                self.keep_up(index, step, tasks).await;
            }
        }
        Ok(())
    }

    /// Shows the account, once its devices are `list` and its workspaces
    /// `account_workspaces`.
    async fn show_account(
        &mut self,
        list: DeviceList,
        account_workspaces: Vec<AccountWorkspace>,
    ) -> Result<(), SyncError> {
        let Some(service) = self.service.as_mut() else {
            return Ok(());
        };
        // A server older than plans answers not_found, and shows no plan.
        let plan = service.client().account().await.ok();
        // An upgrade, or a workspace kept synced from another device, takes
        // effect at the folder's next round rather than its next check (§20).
        if let Some(now) = &plan
            && let Some(sync) = self.folder.sync_mut()
        {
            let status = sync.status();
            let changed = self
                .plan
                .as_ref()
                .is_none_or(|before| super::plan::limits_changed(before, now));
            let behind = super::plan::folder_behind(
                now,
                sync.workspace(),
                status.over_plan,
                status.max_file,
            );
            if changed || behind {
                sync.recheck_plan();
            }
        }
        self.plan = plan;
        let names: std::collections::BTreeMap<Id, String> = account_workspaces
            .iter()
            .map(|row| (row.workspace, row.name.clone()))
            .collect();
        let plan = self
            .plan
            .as_ref()
            .and_then(|report| super::plan::view(report, &names));
        let attached = self.folder.sync_mut().map(|sync| sync.workspace());
        self.reset_requests = match attached {
            Some(workspace) => service.reset_requests(workspace).await.unwrap_or_default(),
            None => Vec::new(),
        };
        self.changed_chains = service.changed_chains().await;
        let two_chains = service.kept_heads().two_current_chains();
        let refused = service.kept_heads().refused_accounts();
        let this = service.credentials().keys.device();
        let own_keys = service.credentials().keys.clone();
        let own_account = service.credentials().account;
        let effective_name = crate::sync::device_names::effective_device_name(
            &self.app_data,
            (self.device_name)().as_deref(),
        );
        let pending_cards: BTreeMap<Id, sync_protocol::records::Card> = self
            .requests
            .iter()
            .map(|request| (request.card.device, request.card.clone()))
            .collect();
        let mut live_names: BTreeMap<Id, String> = BTreeMap::new();
        if let Ok(chain) = service.own_chain().await {
            let verified = service
                .fetch_device_names(&chain, &pending_cards)
                .await
                .ok()
                .flatten();
            let server_own = verified.as_ref().and_then(|v| v.names.get(&this));
            if let Err(error) = service
                .sync_own_device_name(&chain, effective_name.as_deref(), server_own, false)
                .await
            {
                tracing::debug!(?error, "own device name sync skipped");
            }
            if let Some(verified_ref) = verified.as_ref() {
                let active_ids: Vec<Id> = chain
                    .active_at(chain.head_seqno())
                    .into_iter()
                    .map(|state| state.card.device)
                    .collect();
                let needs_backfill = verified_ref.names.values().any(|info| {
                    active_ids
                        .iter()
                        .any(|recipient| !info.wrapped_for.contains(recipient))
                });
                if needs_backfill
                    && let Err(error) = crate::sync::device_names::backfill_missing_envelopes(
                        service.client(),
                        &own_keys,
                        own_account,
                        &chain,
                        verified_ref,
                        None,
                    )
                    .await
                {
                    tracing::debug!(?error, "device name backfill skipped");
                }
                for (device, info) in &verified_ref.names {
                    live_names.insert(*device, info.name.clone());
                }
            }
        }
        if let Some(name) = effective_name {
            live_names.insert(this, name);
        }
        let mut alert_names = service
            .device_name_cache()
            .map(|cache| cache.cached_names())
            .unwrap_or_default();
        alert_names.extend(live_names.iter().map(|(id, name)| (*id, name.clone())));
        self.device_names = alert_names.clone();

        let disambig_input: Vec<(Id, u64, Option<&str>)> = list
            .active
            .iter()
            .filter(|row| !row.recovery)
            .filter(|row| !(row.card.device == this && !live_names.contains_key(&row.card.device)))
            .map(|row| {
                (
                    row.card.device,
                    row.added_at,
                    live_names.get(&row.card.device).map(String::as_str),
                )
            })
            .collect();
        let active_dups = crate::sync::device_names::disambiguate_active_devices(&disambig_input);
        let mut devices = Vec::new();
        for row in &list.active {
            let is_this = row.card.device == this;
            let display_name = (!row.recovery)
                .then(|| live_names.get(&row.card.device).cloned())
                .flatten();
            let duplicate_index = active_dups.get(&row.card.device).copied().flatten();
            devices.push(DeviceEntry {
                device: row.card.device,
                fingerprint: fingerprint(&row.fingerprint),
                display_name,
                duplicate_index,
                this_device: is_this,
                recovery: row.recovery,
                removed: false,
            });
        }
        let changed: Vec<AlertEntry> = self
            .reset_requests
            .iter()
            .map(|request| AlertEntry {
                text: format!(
                    "The devices of account {} changed. A new device wants to join. Compare the approval code with that person before you accept.",
                    short_id(&request.head.account)
                ),
                end_sessions: None,
                check_again: None,
            })
            .chain(self.changed_chains.iter().map(|(account, _)| {
                AlertEntry {
                    text: format!(
                        "The devices of account {} changed. An owner or admin accepts the reset after comparing an approval code with that person.",
                        short_id(account)
                    ),
                    end_sessions: None,
                    check_again: None,
                }
            }))
            .chain(two_chains.iter().map(|account| AlertEntry {
                text: format!(
                    "Your workspaces name two different device lists for account {}. Ask that person whether they reset their devices.",
                    short_id(account)
                ),
                end_sessions: None,
                check_again: None,
            }))
            .chain(refused.iter().map(|(account, _)| AlertEntry {
                text: format!(
                    "Noura stopped trusting the device list of account {}, so shared workspaces wait until the server is repaired or they reset their devices.",
                    short_id(account)
                ),
                end_sessions: None,
                check_again: Some(*account),
            }))
            .collect();
        let alerts = list
            .alerts
            .iter()
            .map(|alert| {
                let text = alert_text(alert, &alert_names);
                if let DeviceAlert::UnverifiedWorkspace { code, .. } = alert {
                    tracing::debug!(code, "a workspace didn't verify");
                }
                // A card with no session left holds nothing more to end.
                let end_sessions = match alert {
                    DeviceAlert::UnknownCard { card, sessions } if *sessions > 0 => {
                        Some(card.device)
                    }
                    _ => None,
                };
                AlertEntry {
                    text,
                    end_sessions,
                    check_again: None,
                }
            })
            .chain(changed)
            .collect();
        let reset_requests = self
            .reset_requests
            .iter()
            .map(|request| RequestEntry {
                device: request.card.device,
                fingerprint: fingerprint(&request.fingerprint),
                display_name: None,
                duplicate_index: None,
            })
            .collect();
        let pending_input: Vec<(Id, Option<&str>)> = self
            .requests
            .iter()
            .map(|request| {
                (
                    request.card.device,
                    live_names.get(&request.card.device).map(String::as_str),
                )
            })
            .collect();
        let pending_dups = crate::sync::device_names::disambiguate_pending_requests(&pending_input);
        let requests = self
            .requests
            .iter()
            .zip(pending_dups)
            .map(|(request, duplicate_index)| RequestEntry {
                device: request.card.device,
                fingerprint: fingerprint(&request.fingerprint),
                display_name: live_names.get(&request.card.device).cloned(),
                duplicate_index,
            })
            .collect();
        // A sign-in, reset or recovery under way keeps its screen, such as
        // the field for the emailed code; the refresh after it ends shows
        // the account.
        let under_way = self.sign_in.is_some()
            || self.reset_setup.is_some()
            || self.join_setup.is_some()
            || self.recovery_setup.is_some()
            || self.reset.is_some()
            || self.recovery.is_some()
            || self.candidate.is_some();
        self.shared.update(|screen| {
            if under_way && !matches!(screen.phase, AccountPhase::SignedIn(_)) {
                return;
            }
            screen.busy = false;
            let mut view = match std::mem::take(&mut screen.phase) {
                AccountPhase::SignedIn(view) => view,
                _ => Box::default(),
            };
            view.devices = devices;
            view.alerts = alerts;
            view.workspaces = account_workspaces;
            view.plan = plan;
            view.requests = requests;
            view.reset_requests = reset_requests;
            screen.phase = AccountPhase::SignedIn(view);
        });
        // A server that answers again clears the network problem its last
        // failed answer left.
        self.reachable();
        Ok(())
    }

    fn signed_in(&self, change: impl FnOnce(&mut SignedInView)) {
        self.shared.update(|screen| {
            if let AccountPhase::SignedIn(view) = &mut screen.phase {
                change(view);
            }
        });
    }

    async fn handle(&mut self, action: AccountAction) {
        self.shared.update(|screen| screen.problem = None);
        self.settle_workspaces().await;
        if let Err(error) = Box::pin(self.carry_out(action)).await {
            self.fail(&error);
        }
    }

    async fn carry_out(&mut self, action: AccountAction) -> Result<(), SyncError> {
        match action {
            AccountAction::SetServer(text) => {
                let problem = sign_in_server(&text).err().map(str::to_owned);
                self.shared.update(|screen| {
                    screen.server = text;
                    screen.server_problem = problem;
                });
            }
            AccountAction::SignIn => {
                let typed = self
                    .shared
                    .screen
                    .lock()
                    .map(|s| s.server.clone())
                    .unwrap_or_default();
                let server = sign_in_server(&typed).map_err(|e| SyncError::Invalid(e.into()))?;
                self.server = server;
                self.remember();
                self.shared.update(|screen| screen.busy = true);
                self.start_sign_in(Purpose::Join).await?;
            }
            AccountAction::Retry => {
                self.judge_own_chain_again()?;
                self.resume().await;
            }
            AccountAction::CheckChainAgain(account) => {
                let store = self.store.clone();
                let service = self.service.as_mut().ok_or_else(not_signed_in)?;
                service.kept_heads_mut().clear_refusal(&account, &*store)?;
                self.open_workspaces().await?;
                self.refresh().await?;
            }
            AccountAction::CancelSignIn => {
                self.sign_in = None;
                self.reset_setup = None;
                self.join_setup = None;
                self.recovery_setup = None;
                self.candidate = None;
                if let Some(invited) = self.invited.as_mut() {
                    invited.accepting = false;
                }
                self.shared
                    .update(|screen| screen.phase = AccountPhase::SignedOut);
            }
            AccountAction::ConfirmCode => {
                if let Some(waiting) = self.candidate.as_mut() {
                    waiting.candidate.confirm();
                    self.shared.update(|screen| {
                        if let AccountPhase::WaitingForApproval { confirmed, .. } =
                            &mut screen.phase
                        {
                            *confirmed = true;
                        }
                    });
                }
            }
            AccountAction::Approve(index) => {
                let request = self
                    .requests
                    .get(index)
                    .cloned()
                    .ok_or_else(|| SyncError::Invalid("That request ended.".into()))?;
                let (display_name, duplicate_index) = {
                    let screen = self
                        .shared
                        .screen
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    match &screen.phase {
                        AccountPhase::SignedIn(view) => view
                            .requests
                            .iter()
                            .find(|entry| entry.device == request.card.device)
                            .map(|entry| (entry.display_name.clone(), entry.duplicate_index))
                            .unwrap_or_else(|| {
                                (self.device_names.get(&request.card.device).cloned(), None)
                            }),
                        _ => (self.device_names.get(&request.card.device).cloned(), None),
                    }
                };
                let service = self.service.as_mut().ok_or_else(not_signed_in)?;
                let offer = service
                    .offer_approval(&request, &mut self.workspaces)
                    .await?;
                let view = ApprovalView {
                    device: request.card.device,
                    fingerprint: fingerprint(&offer.fingerprint()),
                    display_name,
                    duplicate_index,
                    code: None,
                };
                self.offer = Some(offer);
                self.signed_in(|signed_in| signed_in.approval = Some(view));
            }
            AccountAction::ConfirmApproval => {
                let offer = self
                    .offer
                    .take()
                    .ok_or_else(|| SyncError::Invalid("No approval is open.".into()))?;
                let service = self.service.as_mut().ok_or_else(not_signed_in)?;
                // Confirming spends the offer, so the approval leaves the
                // screen whether or not it commits.
                let confirmed = service.confirm_approval(offer, &mut self.workspaces).await;
                self.signed_in(|view| view.approval = None);
                confirmed?;
                self.refresh().await?;
            }
            AccountAction::CancelApproval => {
                if let (Some(offer), Some(service)) = (self.offer.take(), self.service.as_mut()) {
                    service.cancel_approval(offer);
                }
                self.candidate = None;
                self.signed_in(|view| view.approval = None);
            }
            AccountAction::Remove(device) => {
                let service = self.service.as_mut().ok_or_else(not_signed_in)?;
                let preview = service.removal_preview(device).await?;
                let keepable: BTreeSet<Id> = preview.keepable.iter().copied().collect();
                let labels = self.keep_labels();
                let label = |id: &Id| {
                    labels
                        .get(id)
                        .cloned()
                        .unwrap_or_else(|| "Device".to_owned())
                };
                let view = RemovalView {
                    target: device,
                    label: label(&device),
                    with_it: preview
                        .with_it
                        .iter()
                        .map(|card| {
                            (
                                card.device,
                                label(&card.device),
                                keepable.contains(&card.device),
                            )
                        })
                        .collect(),
                    keep: BTreeSet::new(),
                };
                self.signed_in(|signed_in| signed_in.removal = Some(view));
            }
            AccountAction::RenameDevice(raw) => {
                let _ = crate::sync::device_names::write_local_override(&self.app_data, &raw)?;
                let effective = crate::sync::device_names::effective_device_name(
                    &self.app_data,
                    (self.device_name)().as_deref(),
                );
                if let Some(service) = self.service.as_mut() {
                    let chain = service.own_chain().await?;
                    let this = service.credentials().keys.device();
                    let pending = BTreeMap::new();
                    let verified = service
                        .fetch_device_names(&chain, &pending)
                        .await
                        .ok()
                        .flatten();
                    let server_entry = verified.as_ref().and_then(|v| v.names.get(&this));
                    service
                        .sync_own_device_name(&chain, effective.as_deref(), server_entry, true)
                        .await?;
                    self.refresh().await?;
                }
            }
            AccountAction::ToggleKeep(device) => {
                self.shared.update(|screen| match &mut screen.phase {
                    AccountPhase::SignedIn(view) => {
                        if let Some(removal) = &mut view.removal
                            && removal
                                .with_it
                                .iter()
                                .any(|(id, _, keepable)| *id == device && *keepable)
                            && !removal.keep.remove(&device)
                        {
                            removal.keep.insert(device);
                        }
                        if let Some(replacement) = &mut view.kit_replacement
                            && replacement.devices.iter().any(|(id, _)| *id == device)
                            && !replacement.keep.remove(&device)
                        {
                            replacement.keep.insert(device);
                        }
                    }
                    AccountPhase::Recovering(view) => {
                        if !view.keep.remove(&device) {
                            view.keep.insert(device);
                        }
                    }
                    _ => {}
                });
            }
            AccountAction::ConfirmRemove => {
                let removal = match &self
                    .shared
                    .screen
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .phase
                {
                    AccountPhase::SignedIn(view) => view.removal.clone(),
                    _ => None,
                }
                .ok_or_else(|| SyncError::Invalid("No removal is open.".into()))?;
                self.shared.update(|screen| screen.busy = true);
                let keep: Vec<Id> = removal.keep.iter().copied().collect();
                let service = self.service.as_mut().ok_or_else(not_signed_in)?;
                let done = service
                    .remove_device(removal.target, &keep, &mut self.workspaces)
                    .await?;
                let changes = done
                    .changes
                    .iter()
                    .map(|change| {
                        let by = self.device_names.get(&change.signer).map(String::as_str);
                        let workspace: String = change.workspace.to_hex().chars().take(8).collect();
                        let undo = if change.undo.is_some() {
                            "Your role can undo it."
                        } else {
                            "Your role can't undo it."
                        };
                        let summary = removed_change_sentence(by, change.kind, &workspace);
                        format!("{summary} {undo}")
                    })
                    .collect();
                self.signed_in(|view| {
                    view.removal = None;
                    view.offer_kit = true;
                    view.removed_changes = changes;
                });
                self.refresh().await?;
            }
            AccountAction::CancelRemove => self.signed_in(|view| view.removal = None),
            AccountAction::EndSessions(device) => {
                let service = self.service.as_mut().ok_or_else(not_signed_in)?;
                service.end_unknown_sessions(device).await?;
                self.refresh().await?;
            }
            AccountAction::ExportKit(path) => {
                self.shared.update(|screen| screen.busy = true);
                let service = self.service.as_mut().ok_or_else(not_signed_in)?;
                // Replacing a kit takes down the devices it recovered unless
                // you keep them, so the app lists them first (§12).
                let recovered = service.kit_replacement().await?;
                if recovered.is_empty() {
                    self.export_kit(path, &[]).await?;
                } else {
                    let labels = self.keep_labels();
                    let view = KitReplacementView {
                        path,
                        devices: recovered
                            .iter()
                            .map(|card| {
                                let label = labels
                                    .get(&card.device)
                                    .cloned()
                                    .unwrap_or_else(|| "Device".to_owned());
                                (card.device, label)
                            })
                            .collect(),
                        keep: BTreeSet::new(),
                    };
                    self.shared.update(|screen| {
                        screen.busy = false;
                        if let AccountPhase::SignedIn(signed_in) = &mut screen.phase {
                            signed_in.kit_replacement = Some(view);
                        }
                    });
                }
            }
            AccountAction::ConfirmExportKit => {
                let replacement = match &self
                    .shared
                    .screen
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .phase
                {
                    AccountPhase::SignedIn(view) => view.kit_replacement.clone(),
                    _ => None,
                }
                .ok_or_else(|| SyncError::Invalid("No kit replacement is open.".into()))?;
                self.shared.update(|screen| screen.busy = true);
                let keep: Vec<Id> = replacement.keep.iter().copied().collect();
                self.export_kit(replacement.path, &keep).await?;
            }
            AccountAction::CancelExportKit => self.signed_in(|view| view.kit_replacement = None),
            AccountAction::DismissKit => self.signed_in(|view| view.kit = None),
            AccountAction::Recover { path, secret } => {
                let typed = self
                    .shared
                    .screen
                    .lock()
                    .map(|s| s.server.clone())
                    .unwrap_or_default();
                let server = sign_in_server(&typed).map_err(|e| SyncError::Invalid(e.into()))?;
                let secret = Zeroizing::new(secret);
                let kit = open_kit(&path, &secret)?;
                self.server = server;
                self.remember();
                self.shared.update(|screen| screen.busy = true);
                self.start_sign_in(Purpose::Recover(Box::new(kit))).await?;
            }
            AccountAction::ConfirmRecovery => {
                let recovery = self
                    .recovery
                    .take()
                    .ok_or_else(|| SyncError::Invalid("No recovery is open.".into()))?;
                let keep: Vec<Id> = match &self
                    .shared
                    .screen
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .phase
                {
                    AccountPhase::Recovering(view) => view.keep.iter().copied().collect(),
                    _ => Vec::new(),
                };
                self.shared.update(|screen| screen.busy = true);
                let (service, workspaces, added) = recovery.finish(&keep, &*self.store).await?;
                self.service = Some(service);
                self.workspaces = workspaces;
                let added_members = added_member_lines(&added);
                self.shared.update(|screen| {
                    screen.phase = AccountPhase::SignedIn(Box::new(SignedInView {
                        offer_kit: true,
                        added_members,
                        ..SignedInView::default()
                    }));
                });
                self.refresh().await?;
            }
            AccountAction::OpenInvitation(text) => {
                let text = Zeroizing::new(text);
                self.shared.update(|screen| screen.busy = true);
                let opened = self.open_invitation(&text).await;
                self.shared.update(|screen| screen.busy = false);
                opened?;
            }
            AccountAction::AcceptInvitation => {
                let invited = self
                    .invited
                    .as_mut()
                    .ok_or_else(|| SyncError::Invalid("Open the invitation first.".into()))?;
                invited.accepting = true;
                if self.service.is_some() {
                    self.accept_invited().await?;
                } else if self.sign_in.is_none()
                    && self.candidate.is_none()
                    && self.recovery.is_none()
                {
                    self.remember();
                    self.shared.update(|screen| screen.busy = true);
                    self.start_sign_in(Purpose::Join).await?;
                }
            }
            AccountAction::ConfirmInvitationCode => {
                if let Some(candidate) = self.invited.as_mut().and_then(|i| i.candidate.as_mut()) {
                    candidate.confirm();
                    self.invitation_stage(|stage| {
                        if let InvitationStage::Waiting { confirmed, .. } = stage {
                            *confirmed = true;
                        }
                    });
                }
            }
            AccountAction::CancelInvitation => {
                self.invited = None;
                self.joined = None;
                self.download = None;
                self.signed_in(|view| view.downloading = None);
                self.shared.update(|screen| screen.invitation = None);
            }
            AccountAction::DownloadInvited(folder) => {
                let Some(workspace) = self.joined else {
                    return Err(SyncError::Invalid("You haven't joined a workspace.".into()));
                };
                self.download = Some((workspace, folder));
                self.invitation_stage(|stage| {
                    *stage = InvitationStage::Joined { downloading: true };
                });
            }
            AccountAction::Download { workspace, folder } => {
                self.download = Some((workspace, folder));
                self.signed_in(|view| view.downloading = Some(workspace));
            }
            AccountAction::CancelDownload => self.end_download(),
            AccountAction::FolderNotEmpty => {
                return Err(SyncError::Invalid(
                    "Choose an empty folder for the workspace.".into(),
                ));
            }
            AccountAction::StartReset => {
                let typed = self
                    .shared
                    .screen
                    .lock()
                    .map(|s| s.server.clone())
                    .unwrap_or_default();
                self.server = sign_in_server(&typed).map_err(|e| SyncError::Invalid(e.into()))?;
                self.shared.update(|screen| screen.busy = true);
                self.start_sign_in(Purpose::Reset).await?;
            }
            AccountAction::ConfirmReset(code) => {
                let store = self.store.clone();
                let Some(resetting) = self.reset.as_mut() else {
                    return Err(SyncError::Invalid("Ask for a new code first.".into()));
                };
                let done = crate::sync::reset::reset(
                    &mut resetting.client,
                    &*store,
                    resetting.account,
                    &resetting.keys,
                    &resetting.token,
                    code.trim(),
                )
                .await?;
                self.reset = None;
                self.drop_service();
                self.retired = done.retired;
                if let Some(device) = done.retired {
                    KeptHeads::forget_retired(&self.state_dir(&device), &device, &*self.store)?;
                }
                self.reset_waits.clear();
                self.connect(done.credentials.clone()).await?;
                let shown = fingerprint(&done.fingerprint);
                self.signed_in(|view| {
                    view.reset_fingerprint = Some(shown);
                    view.offer_kit = true;
                });
            }
            AccountAction::ConfirmResetWait(index) => {
                if let Some(candidate) = self.reset_waits.get_mut(index) {
                    candidate.confirm();
                    self.signed_in(|view| {
                        if let Some(line) = view.reset_waits.get_mut(index) {
                            line.confirmed = true;
                        }
                    });
                }
            }
            AccountAction::SetUpAfterReset(index) => {
                if self.reset_waits.get(index).is_none() {
                    return Err(SyncError::Invalid("That workspace no longer waits.".into()));
                }
                let service = self.service.as_mut().ok_or_else(not_signed_in)?;
                self.folder
                    .set_up_after_reset(service, self.retired, &self.app_data)
                    .await
                    .map_err(|error| match error {
                        SyncError::Refused { code, .. } if code == "forbidden" => {
                            SyncError::Invalid(ANOTHER_MANAGER.into())
                        }
                        other => other,
                    })?;
                self.reset_waits.remove(index);
                self.show_reset_waits();
            }
            AccountAction::AcceptReset(index) => {
                let request = self
                    .reset_requests
                    .get(index)
                    .cloned()
                    .ok_or_else(|| SyncError::Invalid("That request ended.".into()))?;
                let service = self.service.as_mut().ok_or_else(not_signed_in)?;
                let sync = self.folder.sync_mut().ok_or_else(not_signed_in)?;
                let mut remote = sync.open_for_reset(service).await?;
                let offer = service.offer_invited(&request, &mut remote).await?;
                let view = ApprovalView {
                    device: request.card.device,
                    fingerprint: fingerprint(&request.fingerprint),
                    display_name: None,
                    duplicate_index: None,
                    code: None,
                };
                self.accepting = Some(offer);
                self.signed_in(|signed_in| signed_in.reset_approval = Some(view));
            }
            AccountAction::ConfirmAcceptReset => {
                let offer = self
                    .accepting
                    .take()
                    .ok_or_else(|| SyncError::Invalid("That acceptance ended.".into()))?;
                let service = self.service.as_mut().ok_or_else(not_signed_in)?;
                let sync = self.folder.sync_mut().ok_or_else(not_signed_in)?;
                sync.accept_reset(service, offer).await?;
                self.signed_in(|signed_in| signed_in.reset_approval = None);
                self.refresh().await?;
            }
            AccountAction::CancelAcceptReset => {
                if let (Some(offer), Some(service)) = (self.accepting.take(), self.service.as_mut())
                {
                    service.cancel_approval(offer);
                }
                self.signed_in(|signed_in| signed_in.reset_approval = None);
            }
            AccountAction::SignOut => {
                let service = self.service.as_mut().ok_or_else(not_signed_in)?;
                let last_device = service.is_last_device().await?;
                self.signed_in(|view| view.sign_out = Some(SignOutView { last_device }));
            }
            AccountAction::ConfirmSignOut => {
                let service = self.service.as_mut().ok_or_else(not_signed_in)?;
                self.shared.update(|screen| screen.busy = true);
                let (server, account) = (
                    service.client().base().to_owned(),
                    service.credentials().account,
                );
                // A held workspace is left out of `workspaces`, and its
                // folder still has a mark and a blob wrap key.
                let kept: Vec<Id> = Registry::open(&self.app_data)
                    .iter()
                    .flat_map(Registry::folders)
                    .filter(|folder| folder.server == server && folder.account == account)
                    .map(|folder| folder.workspace)
                    .chain(self.held_out.iter().copied())
                    .chain(self.unopened.iter().copied())
                    .collect();
                // The service stays when the sign-out fails, so you can try
                // again.
                service
                    .sign_out(&mut self.workspaces, &kept, &*self.store)
                    .await?;
                crate::sync::device_names::delete_local_override(&self.app_data);
                self.drop_service();
                self.clear_sign_in_again();
                self.shared.update(|screen| {
                    screen.busy = false;
                    screen.phase = AccountPhase::SignedOut;
                });
            }
            AccountAction::CancelSignOut => self.signed_in(|view| view.sign_out = None),
            AccountAction::DeleteAccount => {
                let service = self.service.as_mut().ok_or_else(not_signed_in)?;
                self.shared.update(|screen| screen.busy = true);
                let (server, account, device) = (
                    service.client().base().to_owned(),
                    service.credentials().account,
                    service.credentials().keys.device(),
                );
                let kept: Vec<Id> = Registry::open(&self.app_data)
                    .iter()
                    .flat_map(Registry::folders)
                    .filter(|folder| folder.server == server && folder.account == account)
                    .map(|folder| folder.workspace)
                    .chain(self.held_out.iter().copied())
                    .chain(self.unopened.iter().copied())
                    .collect();
                // Keep the service and screen intact when deletion fails so the
                // user can retry.
                service
                    .delete_account(&self.workspaces, &kept, &*self.store)
                    .await?;
                if let Ok(mut registry) = Registry::open(&self.app_data) {
                    let bound: Vec<Id> = registry
                        .folders()
                        .iter()
                        .filter(|folder| folder.server == server && folder.account == account)
                        .map(|folder| folder.workspace)
                        .collect();
                    for workspace in bound {
                        let _ = registry.remove(&server, &account, &workspace);
                    }
                }
                let _ = std::fs::remove_dir_all(self.state_dir(&device));
                crate::sync::device_names::delete_local_override(&self.app_data);
                self.reset = None;
                self.retired = None;
                self.reset_waits.clear();
                self.drop_service();
                self.clear_sign_in_again();
                self.shared.update(|screen| {
                    screen.busy = false;
                    screen.can_retry = false;
                    screen.offline = false;
                    screen.reconnecting = false;
                    screen.problem = None;
                    screen.phase = AccountPhase::SignedOut;
                });
            }
            AccountAction::Upgrade => self.open_account_page("/account")?,
            AccountAction::ManageBilling => self.open_account_page("/account/billing")?,
            AccountAction::KeepSynced(workspace) => {
                let report = self.plan.as_ref().ok_or_else(not_signed_in)?;
                let chosen = super::plan::keeping(report, workspace);
                let service = self.service.as_mut().ok_or_else(not_signed_in)?;
                service.client().set_active_workspaces(chosen).await?;
                if let Some(sync) = self.folder.sync_mut() {
                    sync.recheck_plan();
                }
                self.refresh().await?;
            }
        }
        Ok(())
    }

    /// Opens a page of the sync server's account pages in the browser.
    fn open_account_page(&self, path: &str) -> Result<(), SyncError> {
        let url = format!("{}{path}", self.server.trim_end_matches('/'));
        (self.open_browser)(&url)
            .map_err(|_| SyncError::Invalid("Noura couldn't open your web browser.".into()))
    }

    /// Polls what waits: the device grant, the new device's approval, the
    /// approving device's code, and every few seconds the device list.
    async fn tick(&mut self) {
        match self.poll().await {
            Ok(()) => {}
            Err(SyncError::Refused { code, .. })
                if code == "unauthorized" && self.service.is_some() =>
            {
                self.session_ended();
            }
            Err(error) => {
                if matches!(error, SyncError::Network(_)) {
                    self.folder.connection_lost();
                }
                self.fail(&error);
            }
        }
    }

    /// Tries the server again while the stored device waits for it, unless
    /// you're signing in, which connects by itself.
    async fn reconnect_when_due(&mut self) {
        let due = self
            .reconnect
            .is_some_and(|reconnect| Instant::now() >= reconnect.at);
        let signing_in = self.sign_in.is_some()
            || self.join_setup.is_some()
            || self.recovery_setup.is_some()
            || self.candidate.is_some()
            || self.recovery.is_some()
            || self.reset_setup.is_some()
            || self.reset.is_some();
        if due && self.service.is_none() && !signing_in {
            self.resume().await;
        }
    }

    async fn poll(&mut self) -> Result<(), SyncError> {
        self.reconnect_when_due().await;
        if self.reset_setup.is_some() {
            self.set_up_reset().await?;
        }
        if self.join_setup.is_some() {
            self.set_up_join().await?;
        }
        if self.recovery_setup.is_some() {
            self.set_up_recovery().await?;
        }
        if let Some(pending) = self.sign_in.as_mut()
            && Instant::now() >= pending.next_poll
        {
            match pending.grant.poll_once().await {
                Ok(Some(signed_in)) => {
                    self.reachable();
                    let purpose = self.sign_in.take().map(|p| p.purpose);
                    match purpose {
                        Some(Purpose::Recover(kit)) => self.begin_recovery(signed_in, *kit).await?,
                        Some(Purpose::Reset) => self.begin_reset(signed_in).await?,
                        _ => self.joined(signed_in).await?,
                    }
                }
                Ok(None) => {
                    pending.next_poll =
                        Instant::now() + Duration::from_secs(pending.grant.interval());
                    self.reachable();
                }
                // A server it can't reach leaves the grant for the next
                // poll.
                Err(error @ SyncError::Network(_)) => {
                    pending.next_poll =
                        Instant::now() + Duration::from_secs(pending.grant.interval());
                    return Err(error);
                }
                Err(error) => {
                    self.sign_in = None;
                    self.shared
                        .update(|screen| screen.phase = AccountPhase::SignedOut);
                    return Err(error);
                }
            }
        }
        self.poll_resets().await?;
        if let Some(waiting) = self.candidate.as_mut() {
            match waiting.candidate.poll().await {
                Ok(CandidateStep::Code(code)) => self.shared.update(|screen| {
                    if let AccountPhase::WaitingForApproval { code: shown, .. } = &mut screen.phase
                    {
                        *shown = Some(code);
                    }
                }),
                Ok(CandidateStep::Waiting) => {}
                // A server it can't reach leaves the request for the next
                // poll.
                Err(error @ SyncError::Network(_)) => return Err(error),
                Err(error) => {
                    self.candidate = None;
                    self.shared
                        .update(|screen| screen.phase = AccountPhase::SignedOut);
                    return Err(error);
                }
            }
            let store = self.store.clone();
            if let Some(waiting) = self.candidate.as_mut()
                && let Some(credentials) = waiting
                    .candidate
                    .joined(&mut waiting.heads, &*store)
                    .await?
            {
                self.candidate = None;
                self.connect(credentials).await?;
            }
        }
        self.post_request_again().await?;
        self.poll_invited().await?;
        self.poll_download().await?;
        if let (Some(offer), Some(service)) = (self.offer.as_mut(), self.service.as_mut()) {
            match service.approval_code(offer).await {
                Ok(Some(code)) => self.signed_in(|view| {
                    if let Some(approval) = &mut view.approval {
                        approval.code = Some(code);
                    }
                }),
                Ok(None) => {}
                // A server it can't reach leaves the offer for the next
                // poll.
                Err(error @ SyncError::Network(_)) => return Err(error),
                // An expired offer, or a nonce that doesn't open the
                // commitment, ends the attempt on this device too.
                Err(error) => {
                    self.offer = None;
                    self.signed_in(|view| view.approval = None);
                    return Err(error);
                }
            }
        }
        let due = !matches!(self.refreshing, Refreshing::Idle)
            || self
                .last_refresh
                .is_none_or(|at| at.elapsed() >= self.refresh_every());
        if self.service.is_some() && self.offer.is_none() && due && self.part_due() {
            let part = self.refresh_part().await;
            self.last_part = Some(Instant::now());
            self.members_last = false;
            part?;
        }
        Ok(())
    }

    /// Posts this new device's request again once the last one lapsed, so
    /// the wait doesn't end in silence (§10).
    async fn post_request_again(&mut self) -> Result<(), SyncError> {
        let now = self.request_clock();
        let Some(waiting) = self.candidate.as_mut() else {
            return Ok(());
        };
        if !waiting.candidate.lapses(now) {
            return Ok(());
        }
        match waiting.candidate.post_again().await {
            Ok(()) => {
                waiting.candidate.posted_at(now);
                if let Some(name) = crate::sync::device_names::effective_device_name(
                    &self.app_data,
                    (self.device_name)().as_deref(),
                ) {
                    waiting.candidate.publish_device_name(&name).await;
                }
            }
            // A server it can't reach leaves the request for the next poll.
            Err(error @ SyncError::Network(_)) => return Err(error),
            Err(error) => {
                self.candidate = None;
                self.shared
                    .update(|screen| screen.phase = AccountPhase::SignedOut);
                return Err(error);
            }
        }
        self.shared.update(|screen| {
            if let AccountPhase::WaitingForApproval {
                code, confirmed, ..
            } = &mut screen.phase
            {
                *code = None;
                *confirmed = false;
            }
        });
        Ok(())
    }

    /// The time a waiting request compares its age with.
    fn request_clock(&self) -> Instant {
        Instant::now() + self.request_clock_ahead
    }

    fn invitation_stage(&self, change: impl FnOnce(&mut InvitationStage)) {
        self.shared.update(|screen| {
            if let Some(view) = &mut screen.invitation {
                change(&mut view.stage);
            }
        });
    }

    /// Opens the link you pasted and shows what its context says (§11). A
    /// computer with no account takes the link's server as its own.
    async fn open_invitation(&mut self, text: &str) -> Result<(), SyncError> {
        let link = InvitationLink::parse(text)?;
        let opened = match self.service.as_mut() {
            Some(service) => service.open_invitation(&link).await?,
            None => {
                let server =
                    server_address(&link.origin).map_err(|e| SyncError::Invalid(e.into()))?;
                let opened = open_signed_out(&server, &link).await?;
                self.server = server.clone();
                self.shared.update(|screen| {
                    screen.server = server;
                    screen.server_problem = None;
                });
                opened
            }
        };
        let view = InvitationView {
            workspace: opened.workspace_name.clone(),
            inviter: opened.inviter_name.clone(),
            role: role_name(opened.role).to_lowercase(),
            stage: InvitationStage::Opened,
        };
        self.invited = Some(Invited {
            link,
            opened,
            accepting: false,
            nonce: crate::sync::approval::nonce()?,
            candidate: None,
        });
        self.shared.update(|screen| screen.invitation = Some(view));
        Ok(())
    }

    /// Accepts the invitation, which grants nothing, and posts this
    /// device's approval request (§10, §11).
    async fn accept_invited(&mut self) -> Result<(), SyncError> {
        let (Some(invited), Some(service)) = (self.invited.as_mut(), self.service.as_mut()) else {
            return Ok(());
        };
        // Accepting again from the same account changes nothing, and the
        // same nonce posts the same request, so a server it can't reach
        // leaves both for the next poll.
        let accepted = async {
            service.accept_invitation(&invited.link).await?;
            service
                .request_invited_approval_with(&invited.link, &invited.opened, invited.nonce)
                .await
        }
        .await;
        let mut candidate = match accepted {
            Ok(candidate) => candidate,
            Err(error @ SyncError::Network(_)) => return Err(error),
            Err(error) => {
                invited.accepting = false;
                return Err(error);
            }
        };
        invited.accepting = false;
        candidate.posted_at(Instant::now() + self.request_clock_ahead);
        invited.candidate = Some(candidate);
        let shown = fingerprint(&service.credentials().card().fingerprint());
        self.invitation_stage(|stage| {
            *stage = InvitationStage::Waiting {
                fingerprint: shown,
                code: None,
                confirmed: false,
            };
        });
        Ok(())
    }

    /// Follows the invited device's approval: accepts once a sign-in ends,
    /// shows the code once an offer arrives, and joins once the inviting
    /// device committed what you confirmed.
    async fn poll_invited(&mut self) -> Result<(), SyncError> {
        if self.service.is_some() && self.invited.as_ref().is_some_and(|i| i.accepting) {
            self.accept_invited().await?;
        }
        let (Some(invited), Some(service)) = (self.invited.as_mut(), self.service.as_mut()) else {
            return Ok(());
        };
        let Some(candidate) = invited.candidate.as_mut() else {
            return Ok(());
        };
        let joined = async {
            let step = service.poll_invited(candidate).await?;
            Ok::<_, SyncError>((step, service.join_invited(candidate).await?))
        }
        .await;
        let workspace = candidate.workspace();
        match joined {
            Ok((step, joined)) => {
                if let CandidateStep::Code(code) = step {
                    self.invitation_stage(|stage| {
                        if let InvitationStage::Waiting { code: shown, .. } = stage {
                            *shown = Some(code);
                        }
                    });
                }
                if joined {
                    self.invited = None;
                    self.join_workspace(workspace).await?;
                    return Ok(());
                }
                self.post_invited_again().await
            }
            // A server it can't reach leaves the request for the next poll.
            Err(error @ SyncError::Network(_)) => Err(error),
            Err(error) => {
                self.invited = None;
                self.shared.update(|screen| screen.invitation = None);
                Err(match error {
                    SyncError::Check("sync_approval_mismatch") => SyncError::Invalid(
                        "The approval didn't match your invitation. Ask for a new link.".into(),
                    ),
                    other => other,
                })
            }
        }
    }

    /// Posts the invited device's request again once the last one lapsed,
    /// while the invitation stays open (§10, §11).
    async fn post_invited_again(&mut self) -> Result<(), SyncError> {
        let now = self.request_clock();
        let (Some(invited), Some(service)) = (self.invited.as_mut(), self.service.as_mut()) else {
            return Ok(());
        };
        if !invited.candidate.as_ref().is_some_and(|c| c.lapses(now)) {
            return Ok(());
        }
        let fresh = service
            .request_invited_approval(&invited.link, &invited.opened)
            .await;
        match fresh {
            Ok(mut candidate) => {
                candidate.posted_at(now);
                invited.candidate = Some(candidate);
            }
            // A server it can't reach leaves the request for the next poll.
            Err(error @ SyncError::Network(_)) => return Err(error),
            Err(error) => {
                self.invited = None;
                self.shared.update(|screen| screen.invitation = None);
                return Err(error);
            }
        }
        self.invitation_stage(|stage| {
            if let InvitationStage::Waiting {
                code, confirmed, ..
            } = stage
            {
                *code = None;
                *confirmed = false;
            }
        });
        Ok(())
    }

    /// Opens the workspace you joined and records your account's head
    /// there, so your other devices trust it (§10 step 6). A failed push
    /// goes to the key upkeep.
    async fn join_workspace(&mut self, workspace: Id) -> Result<(), SyncError> {
        self.open_workspaces().await?;
        if let (Some(service), Some(remote)) = (
            self.service.as_mut(),
            self.workspaces
                .iter_mut()
                .find(|r| r.workspace == workspace),
        ) {
            let own = match service.pending_heads(remote).await {
                Ok(heads) => heads.into_iter().find(|head| head.own),
                Err(error) => {
                    tracing::warn!(kind = ?error.code(), "this account's head waits for the upkeep");
                    None
                }
            };
            if let Some(own) = own
                && let Err(error) = service.push_pending_head(remote, &own).await
            {
                tracing::warn!(kind = ?error.code(), "this account's head waits for the upkeep");
            }
        }
        self.joined = Some(workspace);
        self.invitation_stage(|stage| *stage = InvitationStage::Joined { downloading: false });
        Ok(())
    }

    /// Starts the download once the windows show the folder you chose.
    async fn poll_download(&mut self) -> Result<(), SyncError> {
        let (Some((workspace, folder)), Some(service)) =
            (self.download.as_ref(), self.service.as_mut())
        else {
            return Ok(());
        };
        if !self.folder.shows(folder) {
            return Ok(());
        }
        let workspace = *workspace;
        let done = self
            .folder
            .download(service, workspace, &self.app_data)
            .await;
        self.end_download();
        done?;
        if self.joined == Some(workspace) {
            self.joined = None;
            self.shared.update(|screen| screen.invitation = None);
        }
        // The row shows the folder without waiting for the next refresh.
        self.last_refresh = None;
        Ok(())
    }

    /// Stops waiting for a download's folder. A workspace you joined stays
    /// joined, so you can choose another.
    fn end_download(&mut self) {
        self.download = None;
        self.signed_in(|view| view.downloading = None);
        self.invitation_stage(|stage| {
            if matches!(stage, InvitationStage::Joined { .. }) {
                *stage = InvitationStage::Joined { downloading: false };
            }
        });
    }

    /// The key upkeep that waits its turn (§8, §9): later heads of member
    /// accounts, pending rotations and re-wrap requests in each workspace,
    /// each carried out once its random wait passes. A failure waits for
    /// the next round and goes to the diagnostic log.
    async fn keep_up(
        &mut self,
        index: usize,
        step: UpkeepStep,
        mut tasks: Vec<(crate::sync::upkeep::Task, std::ops::Range<Duration>)>,
    ) {
        let Some(service) = self.service.as_mut() else {
            return;
        };
        if let Some(remote) = self.workspaces.get_mut(index) {
            let done = if service.workspace_held(remote.workspace) {
                Ok(None)
            } else {
                match step {
                    UpkeepStep::Policy => service
                        .refresh_policy(remote)
                        .await
                        .map(|_| Some(UpkeepStep::Keys)),
                    UpkeepStep::Keys => service
                        .refresh_keys(remote)
                        .await
                        .map(|_| Some(UpkeepStep::Tasks)),
                    UpkeepStep::Tasks => service.upkeep_known(remote).await.map(|waiting| {
                        tasks.extend(waiting);
                        None
                    }),
                }
            };
            let next = done.unwrap_or_else(|error| {
                tracing::warn!(kind = ?error.code(), "key upkeep couldn't read a workspace");
                None
            });
            self.refreshing = Refreshing::Upkeep {
                index: if next.is_some() { index } else { index + 1 },
                step: next.unwrap_or(UpkeepStep::Policy),
                tasks,
            };
            return;
        }
        for task in self.upkeep.plan(tasks, Instant::now()) {
            if service.workspace_held(task.workspace()) {
                continue;
            }
            let Some(remote) = self
                .workspaces
                .iter_mut()
                .find(|remote| remote.workspace == task.workspace())
            else {
                continue;
            };
            if let Err(error) = service.run_upkeep(remote, &task).await {
                tracing::warn!(kind = ?error.code(), "key upkeep failed");
            }
        }
    }

    /// Asks the server for a device grant, opens the device page and waits
    /// for you there; [`Driver::poll`] polls it.
    async fn start_sign_in(&mut self, purpose: Purpose) -> Result<(), SyncError> {
        let open = self.open_browser.clone();
        let grant = DeviceSignIn::start(&self.server, &move |url| open(url)).await?;
        let user_code = grant.user_code().to_owned();
        let verification_uri = grant.verification_uri().to_owned();
        self.sign_in = Some(PendingSignIn {
            next_poll: Instant::now() + Duration::from_secs(grant.interval()),
            grant,
            purpose,
        });
        self.shared.update(|screen| {
            screen.busy = false;
            screen.can_retry = false;
            screen.offline = false;
            screen.phase = AccountPhase::SigningIn {
                user_code,
                verification_uri,
            };
        });
        Ok(())
    }

    /// Exports a kit to `path`, keeping `keep` among the devices the old kit
    /// recovered, and shows its secret once.
    async fn export_kit(&mut self, path: PathBuf, keep: &[Id]) -> Result<(), SyncError> {
        let service = self.service.as_mut().ok_or_else(not_signed_in)?;
        let export = service
            .export_kit(&path, keep, &mut self.workspaces)
            .await?;
        let view = KitView {
            path: export.path.clone(),
            secret: export.secret.clone(),
        };
        self.signed_in(|signed_in| {
            signed_in.kit = Some(view);
            signed_in.kit_replacement = None;
            signed_in.offer_kit = false;
        });
        self.refresh().await
    }

    /// Starts recovering with `kit` once the browser sign-in returned a
    /// session (§12, steps 1 to 3), and shows what changed since the kit.
    async fn begin_recovery(
        &mut self,
        signed_in: SignedIn,
        kit: KitPayload,
    ) -> Result<(), SyncError> {
        self.recovery_setup = Some(RecoverySetup { signed_in, kit });
        self.set_up_recovery().await
    }

    /// Goes on with the recovery that signed in. A server it can't reach
    /// keeps it for the next poll, which enrolls the same card again.
    async fn set_up_recovery(&mut self) -> Result<(), SyncError> {
        let Some(setup) = self.recovery_setup.take() else {
            return Ok(());
        };
        self.shared.update(|screen| screen.busy = true);
        let state = self.app_data.join("sync").join("recovery");
        let begun = Recovery::begin(
            &setup.signed_in,
            setup.kit.clone(),
            self.store.clone(),
            &state,
        )
        .await;
        let recovery = match begun {
            Ok(recovery) => {
                self.reachable();
                recovery
            }
            Err(error @ SyncError::Network(_)) => {
                self.recovery_setup = Some(setup);
                return Err(error);
            }
            Err(SyncError::Check("sync_restore_lost")) => {
                self.shared.update(|screen| {
                    screen.busy = false;
                    screen.phase = AccountPhase::KitLost;
                });
                return Ok(());
            }
            Err(error) => {
                self.shared
                    .update(|screen| screen.phase = AccountPhase::SignedOut);
                return Err(error);
            }
        };
        let view = recovery_view(setup.signed_in.account, recovery.review());
        self.recovery = Some(recovery);
        self.shared.update(|screen| {
            screen.busy = false;
            screen.phase = AccountPhase::Recovering(view);
        });
        Ok(())
    }

    /// After the browser sign-in for a reset: a new card, enrolled, and the
    /// emailed code (§7).
    async fn begin_reset(&mut self, signed_in: SignedIn) -> Result<(), SyncError> {
        let keys = sync_key_envelope::v2::DeviceKeys::generate()
            .map_err(|e| SyncError::Invalid(format!("no randomness: {e}")))?;
        self.reset_setup = Some(ResetSetup { signed_in, keys });
        self.set_up_reset().await
    }

    /// Enrolls the reset device's keys and asks for the emailed code. A
    /// server it can't reach keeps the setup for the next poll, which
    /// enrolls the same card again; any other failure ends the reset.
    async fn set_up_reset(&mut self) -> Result<(), SyncError> {
        let Some(setup) = self.reset_setup.as_ref() else {
            return Ok(());
        };
        let set_up = async {
            let signed_in = &setup.signed_in;
            let mut client =
                crate::sync::SyncClient::connect(&signed_in.server, &signed_in.session_token)
                    .await?;
            crate::sync::device::enroll_card(&mut client, &setup.keys, signed_in.account).await?;
            crate::sync::reset::request_code(&mut client).await?;
            Ok::<_, SyncError>(client)
        }
        .await;
        let client = match set_up {
            Ok(client) => client,
            Err(error @ SyncError::Network(_)) => return Err(error),
            Err(error) => {
                self.reset_setup = None;
                return Err(error);
            }
        };
        self.reachable();
        let Some(ResetSetup { signed_in, keys }) = self.reset_setup.take() else {
            return Ok(());
        };
        self.reset = Some(Resetting {
            client,
            keys,
            token: signed_in.session_token,
            account: signed_in.account,
        });
        self.shared.update(|screen| {
            screen.busy = false;
            screen.phase = AccountPhase::ResetCode;
        });
        Ok(())
    }

    /// The reset's progress on both sides: the reset device's codes and
    /// each workspace that accepted it, and the accepting device's code.
    async fn poll_resets(&mut self) -> Result<(), SyncError> {
        let Some(service) = self.service.as_mut() else {
            return Ok(());
        };
        if let Some(offer) = self.accepting.as_mut() {
            match service.approval_code(offer).await {
                Ok(Some(code)) => self.shared.update(|screen| {
                    if let AccountPhase::SignedIn(view) = &mut screen.phase
                        && let Some(approval) = view.reset_approval.as_mut()
                    {
                        approval.code = Some(code);
                    }
                }),
                Ok(None) => {}
                // A server it can't reach leaves the offer for the next
                // poll.
                Err(error @ SyncError::Network(_)) => return Err(error),
                // An expired offer ends the attempt here too, and the rest
                // of the poll goes on from the next tick.
                Err(error) => {
                    self.accepting = None;
                    self.signed_in(|view| view.reset_approval = None);
                    return Err(error);
                }
            }
        }
        let mut accepted = Vec::new();
        let mut changed = false;
        let now = Instant::now() + self.request_clock_ahead;
        for (index, candidate) in self.reset_waits.iter_mut().enumerate() {
            if candidate.lapses(now) {
                changed = true;
                let workspace = candidate.workspace();
                // A reset another device of the new chain took through.
                if service.open_workspace(workspace).await.is_ok() {
                    accepted.push(index);
                } else {
                    match service.request_reset_approval(workspace).await {
                        Ok(mut fresh) => {
                            fresh.posted_at(now);
                            *candidate = fresh;
                        }
                        Err(error) => {
                            tracing::warn!(kind = ?error.code(), "a reset request lapsed");
                        }
                    }
                }
                continue;
            }
            if candidate.confirmed() {
                if service.join_invited(candidate).await.unwrap_or(false) {
                    accepted.push(index);
                }
                continue;
            }
            if let Ok(CandidateStep::Code(_)) = service.poll_invited(candidate).await {
                changed = true;
            }
        }
        let opened: Vec<Id> = accepted
            .iter()
            .rev()
            .map(|index| self.reset_waits.remove(*index).workspace())
            .collect();
        if changed || !opened.is_empty() {
            self.show_reset_waits();
        }
        // The folder bootstraps and matches its files (§7).
        if self
            .folder
            .workspace_of_folder(&self.app_data)
            .is_some_and(|here| opened.contains(&here))
        {
            self.folder
                .act(
                    FolderSyncAction::Connect,
                    self.service.as_mut(),
                    &self.app_data,
                )
                .await;
        }
        Ok(())
    }

    /// Clears the refusal of this device's own chain when you try again
    /// from the stop, so the connect judges the chain afresh.
    fn judge_own_chain_again(&self) -> Result<(), SyncError> {
        let stopped = matches!(
            self.shared
                .screen
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .phase,
            AccountPhase::ChainStopped
        );
        if !stopped {
            return Ok(());
        }
        let Some(stored) = StoredDevice::load(&*self.store, &self.server)? else {
            return Ok(());
        };
        let device = stored.keys()?.device();
        match KeptHeads::open(
            &self.state_dir(&device),
            stored.account,
            device,
            &*self.store,
        ) {
            Ok(mut heads) => heads.clear_refusal(&stored.account, &*self.store),
            // The connect that follows rebuilds heads that were rolled
            // back, keeping the refusals the credential store holds.
            Err(SyncError::Check("sync_journal_rollback")) => {
                KeptHeads::clear_stored_refusal(&device, &stored.account, &*self.store)
            }
            Err(error) => Err(error),
        }
    }

    /// After the browser sign-in: the first device of an account starts its
    /// chain, a device whose session ended takes the new one, and a later
    /// one waits for approval.
    async fn joined(&mut self, signed_in: SignedIn) -> Result<(), SyncError> {
        let before = StoredDevice::load(&*self.store, &signed_in.server)?
            .filter(|stored| stored.account == signed_in.account)
            .map(|stored| stored.keys().map(|keys| keys.device()))
            .transpose()?;
        self.join_setup = Some(JoinSetup {
            signed_in,
            before,
            nonce: crate::sync::approval::nonce()?,
        });
        self.set_up_join().await
    }

    /// Goes on with the sign-in that joins this computer. A server it
    /// can't reach keeps it for the next poll; it ends any other way.
    async fn set_up_join(&mut self) -> Result<(), SyncError> {
        let Some(setup) = self.join_setup.take() else {
            return Ok(());
        };
        match self.join_with(&setup).await {
            Err(error @ SyncError::Network(_)) => {
                self.join_setup = Some(setup);
                Err(error)
            }
            result => {
                if result.is_ok() {
                    self.reachable();
                }
                result
            }
        }
    }

    /// Joins this computer with `setup`'s sign-in. Run again, it enrolls
    /// the keys it kept, finds a genesis it appended, and posts the same
    /// approval request.
    async fn join_with(&mut self, setup: &JoinSetup) -> Result<(), SyncError> {
        let signed_in = &setup.signed_in;
        let before = setup.before;
        match join(signed_in, &*self.store).await? {
            // A first device starts a new chain, so a sync of the account
            // this computer held before ends here (§14).
            Joined::First(credentials) => {
                self.drop_service();
                self.connect(credentials).await
            }
            Joined::Again(credentials) => self.connect(credentials).await,
            Joined::NeedsApproval { keys, client } => {
                let device = keys.device();
                // The card this computer held can't enroll any more.
                if let Some(old) = before.filter(|old| *old != device) {
                    KeptHeads::forget_retired(&self.state_dir(&old), &old, &*self.store)?;
                    self.retired = Some(old);
                }
                let state = self.state_dir(&device);
                let heads = KeptHeads::open(&state, signed_in.account, device, &*self.store)?;
                let mut candidate =
                    Candidate::request_with(client, keys, signed_in.account, setup.nonce).await?;
                if let Some(name) = crate::sync::device_names::effective_device_name(
                    &self.app_data,
                    (self.device_name)().as_deref(),
                ) {
                    candidate.publish_device_name(&name).await;
                }
                candidate.posted_at(self.request_clock());
                let shown = fingerprint(&candidate.fingerprint());
                self.candidate = Some(Waiting { candidate, heads });
                self.shared.update(|screen| {
                    screen.phase = AccountPhase::WaitingForApproval {
                        fingerprint: shown,
                        code: None,
                        confirmed: false,
                    };
                });
                Ok(())
            }
        }
    }
}

fn not_signed_in() -> SyncError {
    SyncError::Invalid("Sign in first.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::recovery::{ReviewChange, ReviewLink};
    use sync_key_envelope::v2::DeviceKeys;

    fn id(byte: u8) -> Id {
        Id([byte; 16])
    }

    #[test]
    fn a_policy_change_alert_names_the_device_the_workspace_and_the_change() {
        let named = BTreeMap::from([
            (id(2), "MacBook Pro".to_owned()),
            (id(4), "Work iPad".to_owned()),
        ]);
        let text = alert_text(
            &DeviceAlert::PolicyChange {
                workspace: id(0xab),
                revision: 7,
                kind: "set_role",
                signer: id(2),
            },
            &named,
        );
        assert_eq!(
            text,
            "MacBook Pro changed a member's role in workspace abababab at revision 7."
        );
        let text = alert_text(
            &DeviceAlert::UnverifiedWorkspace {
                workspace: id(0xcd),
                code: "sync_policy_forked",
            },
            &named,
        );
        assert_eq!(
            text,
            "Noura can't verify workspace cdcdcdcd, so it doesn't sync here."
        );
        let card = DeviceKeys::generate().unwrap().card(id(1));
        let text = alert_text(
            &DeviceAlert::Link {
                seqno: 3,
                kind: "add_device",
                signer: id(4),
                card: card.clone(),
                recovery: false,
            },
            &named,
        );
        assert_eq!(text, "Work iPad added a device to your account.");
        let unknown = alert_text(
            &DeviceAlert::UnknownCard {
                card: card.clone(),
                sessions: 1,
            },
            &named,
        );
        assert_eq!(unknown, "An unapproved device signed in to your account.");
    }

    /// No sentence a screen shows carries a code of the protocol.
    #[test]
    fn a_failure_reads_as_a_sentence_without_its_code() {
        let refused = |code: &str| SyncError::Refused {
            code: code.into(),
            status: 409,
            detail: None,
        };
        for error in [
            SyncError::Check("sync_chain_gap"),
            SyncError::Check("sync_policy_forked"),
            refused("policy_conflict"),
            refused("unauthorized"),
            SyncError::KeyMissing,
            SyncError::ProtocolUnsupported(1),
        ] {
            let text = message(&error);
            assert!(!text.contains('_'), "{text}");
            assert!(!text.starts_with("Sync stopped: "), "{text}");
        }
        assert_eq!(
            message(&refused("unauthorized")),
            crate::account::SESSION_ENDED
        );
    }

    #[test]
    fn the_recovery_review_shows_members_unverified_workspaces_and_added_members() {
        let account = id(1);
        let other = DeviceKeys::generate().unwrap().card(account);
        let review = RecoveryReview {
            links: vec![ReviewLink {
                seqno: 3,
                kind: "add_device",
                signer: id(0x22),
            }],
            changes: vec![ReviewChange {
                workspace: id(0x33),
                revision: 2,
                kind: "add_member",
                signer: id(0x44),
            }],
            members: vec![(id(0x33), vec![account, id(0x55)])],
            devices: vec![other.clone()],
            device_names: BTreeMap::from([
                (id(0x22), "Studio Mac".to_owned()),
                (other.device, "Raph's MacBook Pro".to_owned()),
            ]),
            unverified: vec![(id(0x66), "sync_workspace_unverified")],
        };
        let view = recovery_view(account, &review);
        assert_eq!(
            view.changes,
            vec![
                "Studio Mac added a device to your account.".to_owned(),
                "Another device added a member in workspace 33333333 at revision 2.".to_owned(),
            ]
        );
        assert_eq!(
            view.members,
            vec![
                "Workspace 33333333 has these members: your account, account 55555555.".to_owned()
            ]
        );
        assert_eq!(
            view.unverified,
            vec![
                "Noura couldn't verify workspace 66666666, so the recovery leaves it out."
                    .to_owned()
            ]
        );
        assert_eq!(
            view.devices,
            vec![(other.device, "Raph's MacBook Pro".to_owned())]
        );
        assert_eq!(
            added_member_lines(&[(id(0x33), id(0x77))]),
            vec![
                "Account 77777777 joined workspace 33333333 after you exported the kit.".to_owned()
            ]
        );
    }
}

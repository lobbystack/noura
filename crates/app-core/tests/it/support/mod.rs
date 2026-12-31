//! Shared helpers for the seam 1 tests of file operations.

#![allow(dead_code, reason = "each test file uses a different subset")]

pub mod ai;
pub mod browser;
pub mod calendar;
pub mod commands;
pub mod counting;
pub mod logs;
pub mod orbs;
pub mod plugins;
pub mod projects;
pub mod recipes;
pub mod tasks;
pub mod web;

use std::{
    io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU8, Ordering},
    },
    time::{Duration, Instant},
};

use app_core::{App, Platform, System, WorkspaceService};

/// What the fake system was asked to do, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Trash(PathBuf),
    Reveal(PathBuf),
    OpenFolder(PathBuf),
    OpenTerminal(PathBuf),
    Copy(String),
    OpenUrl(String),
    OpenFile(PathBuf),
}

/// A system that records every request. Its trash moves items to a folder
/// of its own, or refuses, and it can claim to be any platform.
pub struct FakeSystem {
    pub platform: Platform,
    /// `None`: the system has no trash. `Some(false)`: it has one but
    /// refuses every move.
    trash: Option<bool>,
    bin: tempfile::TempDir,
    calls: Mutex<Vec<Call>>,
    /// The hour of the day on the system's clock, 9 am until a test sets
    /// another.
    hour: AtomicU8,
    /// The instant the system's clock reads, this computer's until a test
    /// sets one.
    now: Mutex<Option<jiff::Timestamp>>,
    /// The system's time zone, this computer's until a test sets one.
    time_zone: Mutex<Option<jiff::tz::TimeZone>>,
    /// The system's credential store, in memory, so no test reaches this
    /// computer's own.
    pub credentials: Arc<local_core::MemoryCredentials>,
    /// What plugins pasted and copied, as `paste <text>` and `copy <text>`.
    pub pasted: Arc<Mutex<Vec<String>>>,
    /// Pastes fail, as without Accessibility permission on macOS.
    pub paste_fails: Arc<std::sync::atomic::AtomicBool>,
    /// No program opens links, as on a computer without a mail app.
    pub open_fails: std::sync::atomic::AtomicBool,
    /// The speech engine, which answers with the texts a test gives it.
    pub engine: Arc<speech::engine::FakeEngine>,
    /// An engine in place of [`Self::engine`], such as the real one.
    pub real_engine: Mutex<Option<Arc<dyn speech::engine::Engine>>>,
    /// The microphone and system audio, which hear what a test feeds them.
    pub audio: Arc<speech::audio::FakeAudio>,
    /// The recording indicator and the speakers, which write down what
    /// shows and plays.
    pub signals: Arc<FakeSignals>,
    /// The notification center, which keeps what plugins show.
    pub notifier: Arc<FakeNotifier>,
    /// The credential vault of another computer, in place of the one
    /// every test shares.
    keychain: Mutex<Option<Arc<dyn local_core::CredentialVault>>>,
    /// The language the system runs in.
    pub locale: Mutex<String>,
    /// The account's home folder, which holds its Documents folder.
    pub home: Mutex<Option<PathBuf>>,
}

/// The recording indicator and the speakers, in memory.
#[derive(Default)]
pub struct FakeSignals {
    sights: Mutex<Option<speech::signals::Sights>>,
    /// What each recording and preview showed first.
    shown: Mutex<Vec<speech::signals::Sight>>,
    played: Mutex<Vec<(speech::signals::SoundVoice, speech::signals::Sound)>>,
}

impl FakeSignals {
    /// What the indicator shows now.
    pub fn sight(&self) -> Option<speech::signals::Sight> {
        let sights = self.sights.lock().unwrap().clone();
        sights.and_then(|sights| sights())
    }

    /// What each recording and preview showed first, oldest first. A
    /// preview leaves by itself, so a slow test may never see it.
    pub fn shown(&self) -> Vec<speech::signals::Sight> {
        self.shown.lock().unwrap().clone()
    }

    /// Wait until the indicator is gone once Noura quit. A thread that was
    /// at work as Noura quit may hold the speech service a moment longer.
    /// The caller makes sure that nothing but quitting takes it away.
    pub fn wait_until_gone(&self) {
        let deadline = Instant::now() + app_core::patience(std::time::Duration::from_secs(5));
        while let Some(sight) = self.sight() {
            assert!(
                Instant::now() < deadline,
                "Noura quit and its indicator still shows {sight:?}"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// The sounds so far, oldest first.
    pub fn played(&self) -> Vec<speech::signals::Sound> {
        self.played
            .lock()
            .unwrap()
            .iter()
            .map(|(_, sound)| *sound)
            .collect()
    }

    /// The voices and sounds played so far, oldest first.
    pub fn played_voices(&self) -> Vec<(speech::signals::SoundVoice, speech::signals::Sound)> {
        self.played.lock().unwrap().clone()
    }
}

impl speech::signals::Indicator for FakeSignals {
    fn available(&self) -> bool {
        true
    }

    fn show(&self, sights: speech::signals::Sights) {
        self.shown.lock().unwrap().extend(sights());
        *self.sights.lock().unwrap() = Some(sights);
    }

    fn announce(&self, _: Option<speech::signals::Message>) {}
}

impl speech::signals::Player for FakeSignals {
    fn play(&self, voice: speech::signals::SoundVoice, sound: speech::signals::Sound) {
        self.played.lock().unwrap().push((voice, sound));
    }

    fn length(
        &self,
        _: speech::signals::SoundVoice,
        _: speech::signals::Sound,
    ) -> std::time::Duration {
        std::time::Duration::from_millis(300)
    }

    fn over_bluetooth(&self) -> bool {
        false
    }
}

/// A notification center in memory: what shows now, and a way to choose
/// one as you would.
#[derive(Default)]
pub struct FakeNotifier {
    shown: Mutex<Vec<(app_core::SystemNotification, app_core::NotificationChosen)>>,
    denied: std::sync::atomic::AtomicBool,
}

impl FakeNotifier {
    /// Simulate macOS/OS notification permission being denied so `show` fails.
    pub fn set_denied(&self, denied: bool) {
        self.denied.store(denied, Ordering::SeqCst);
    }

    /// The notifications that show now, oldest first.
    pub fn shown(&self) -> Vec<app_core::SystemNotification> {
        self.shown
            .lock()
            .unwrap()
            .iter()
            .map(|(notification, _)| notification.clone())
            .collect()
    }

    /// Choose the notification `key`, or its action `action`. The
    /// notification goes, as the system takes it away.
    pub fn choose(&self, key: &str, action: Option<&str>) {
        let mut shown = self.shown.lock().unwrap();
        let index = shown
            .iter()
            .position(|(notification, _)| notification.key == key)
            .unwrap_or_else(|| panic!("{key} doesn't show"));
        let (_, chosen) = shown.remove(index);
        drop(shown);
        chosen(action.map(str::to_owned));
    }
}

impl app_core::Notifier for FakeNotifier {
    fn show(
        &self,
        notification: app_core::SystemNotification,
        chosen: app_core::NotificationChosen,
    ) -> Result<(), String> {
        if self.denied.load(Ordering::SeqCst) {
            return Err("Notifications are off for Noura in System Settings.".to_owned());
        }
        let mut shown = self.shown.lock().unwrap();
        shown.retain(|(known, _)| known.key != notification.key);
        shown.push((notification, chosen));
        Ok(())
    }

    fn withdraw(&self, key: &str) {
        self.shown
            .lock()
            .unwrap()
            .retain(|(known, _)| known.key != key);
    }
}

/// Records what plugins paste, in place of the keyboard and clipboard.
struct RecordingPaste(Arc<Mutex<Vec<String>>>, Arc<std::sync::atomic::AtomicBool>);

impl speech::paste::Paster for RecordingPaste {
    fn paste(&self, text: &str, typing: bool) -> speech::Result<()> {
        if self.1.load(Ordering::SeqCst) {
            return Err(speech::SpeechError::failed(
                "paste_keys_failed",
                "Allow Noura in Accessibility.",
            ));
        }
        let how = if typing { "type" } else { "paste" };
        self.0.lock().unwrap().push(format!("{how} {text}"));
        Ok(())
    }

    fn copy(&self, text: &str) -> speech::Result<()> {
        self.0.lock().unwrap().push(format!("copy {text}"));
        Ok(())
    }
}

impl FakeSystem {
    /// A system with a working trash, on this computer's platform.
    pub fn new() -> Arc<Self> {
        Self::build(Platform::current(), Some(true))
    }

    pub fn on(platform: Platform) -> Arc<Self> {
        Self::build(platform, Some(true))
    }

    /// A system whose trash refuses every move.
    pub fn refusing_trash() -> Arc<Self> {
        Self::build(Platform::current(), Some(false))
    }

    /// A system with no trash at all.
    pub fn without_trash() -> Arc<Self> {
        Self::build(Platform::current(), None)
    }

    fn build(platform: Platform, trash: Option<bool>) -> Arc<Self> {
        Arc::new(Self {
            platform,
            trash,
            bin: tempfile::tempdir().unwrap(),
            calls: Mutex::new(Vec::new()),
            hour: AtomicU8::new(9),
            now: Mutex::new(None),
            time_zone: Mutex::new(None),
            credentials: Arc::new(local_core::MemoryCredentials::new()),
            signals: Arc::new(FakeSignals::default()),
            notifier: Arc::new(FakeNotifier::default()),
            pasted: Arc::new(Mutex::new(Vec::new())),
            paste_fails: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            open_fails: std::sync::atomic::AtomicBool::new(false),
            engine: Arc::new(speech::engine::FakeEngine::default()),
            real_engine: Mutex::new(None),
            audio: speech::audio::FakeAudio::new(),
            keychain: Mutex::new(None),
            locale: Mutex::new("en-US".to_owned()),
            home: Mutex::new(None),
        })
    }

    /// Make this the system of another computer, whose device key without
    /// sync has seeds that repeat `seed`, for the profile in `app_data`.
    pub fn on_another_computer(&self, app_data: &Path, seed: u8) {
        let store = local_core::MemorySecrets::new();
        let profile = local_core::Profile::open(app_data).expect("the profile opens");
        let scoped = local_core::MemorySecrets::for_profile(store.vault(), &profile);
        app_core::grants::testing::keep_local_seed(&scoped, seed);
        *self.keychain.lock().unwrap() = Some(Arc::new(store));
    }

    /// Stop the system's clock at `instant`, an RFC 3339 instant, in the
    /// IANA time zone `zone`.
    pub fn set_clock(&self, instant: &str, zone: &str) {
        *self.now.lock().unwrap() = Some(instant.parse().unwrap());
        *self.time_zone.lock().unwrap() = Some(jiff::tz::TimeZone::get(zone).unwrap());
    }

    /// Move the clock a test set `by` on.
    pub fn advance(&self, by: std::time::Duration) {
        let mut now = self.now.lock().unwrap();
        let current = now.expect("the test set the clock");
        *now = Some(current.checked_add(by).unwrap());
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    /// Where the system trash put the item it was given as `name`.
    pub fn in_bin(&self, name: &str) -> PathBuf {
        self.bin.path().join(name)
    }

    /// Set the system's clock to `hour` o'clock.
    pub fn set_hour(&self, hour: u8) {
        self.hour.store(hour, Ordering::SeqCst);
    }

    fn record(&self, call: Call) {
        self.calls.lock().unwrap().push(call);
    }
}

impl System for FakeSystem {
    fn platform(&self) -> Platform {
        self.platform
    }

    fn speech_devices(&self) -> app_core::SpeechDevices {
        app_core::SpeechDevices {
            engine: self
                .real_engine
                .lock()
                .unwrap()
                .clone()
                .unwrap_or_else(|| self.engine.clone()),
            audio: Arc::new(speech::audio::FakeBackend(self.audio.clone())),
            paster: Arc::new(RecordingPaste(
                self.pasted.clone(),
                self.paste_fails.clone(),
            )),
            indicator: self.signals.clone(),
            player: self.signals.clone(),
            notifier: self.notifier.clone(),
            ..app_core::SpeechDevices::fake()
        }
    }

    fn locale(&self) -> Option<String> {
        Some(self.locale.lock().unwrap().clone())
    }

    fn home_folder(&self) -> Option<PathBuf> {
        self.home.lock().unwrap().clone()
    }

    fn documents_folder(&self) -> Option<PathBuf> {
        Some(self.home_folder()?.join("Documents"))
    }

    fn has_trash(&self) -> bool {
        self.trash.is_some()
    }

    fn trash(&self, path: &Path) -> io::Result<()> {
        self.record(Call::Trash(path.to_owned()));
        match self.trash {
            Some(true) => std::fs::rename(path, self.bin.path().join(path.file_name().unwrap())),
            Some(false) => Err(io::Error::other("the trash refused")),
            None => Err(io::Error::new(io::ErrorKind::Unsupported, "no trash")),
        }
    }

    fn reveal(&self, path: &Path) -> io::Result<()> {
        self.record(Call::Reveal(path.to_owned()));
        Ok(())
    }

    fn open_folder(&self, folder: &Path) -> io::Result<()> {
        self.record(Call::OpenFolder(folder.to_owned()));
        Ok(())
    }

    fn open_terminal(&self, folder: &Path) -> io::Result<()> {
        self.record(Call::OpenTerminal(folder.to_owned()));
        Ok(())
    }

    fn copy_text(&self, text: &str) {
        self.record(Call::Copy(text.to_owned()));
    }

    fn open_url(&self, url: &str) -> io::Result<()> {
        if self.open_fails.load(Ordering::SeqCst) {
            return Err(io::ErrorKind::NotFound.into());
        }
        self.record(Call::OpenUrl(url.to_owned()));
        Ok(())
    }

    /// Opens files that exist, as the system's default app would.
    fn open_file(&self, path: &Path) -> io::Result<()> {
        self.record(Call::OpenFile(path.to_owned()));
        if path.is_file() {
            Ok(())
        } else {
            Err(io::Error::new(io::ErrorKind::NotFound, "no such file"))
        }
    }

    fn local_hour(&self) -> u8 {
        self.hour.load(Ordering::SeqCst)
    }

    fn now(&self) -> jiff::Timestamp {
        self.now
            .lock()
            .unwrap()
            .unwrap_or_else(jiff::Timestamp::now)
    }

    fn time_zone(&self) -> jiff::tz::TimeZone {
        self.time_zone
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(jiff::tz::TimeZone::system)
    }

    fn credential_vault(&self) -> Arc<dyn local_core::CredentialVault> {
        let sync = self
            .keychain
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(seeded_sync_vault);
        Arc::new(FakeVault {
            ai: self.credentials.clone(),
            sync,
            caldav: Arc::new(local_core::MemoryVault::new()),
        })
    }

    fn credential_migration_lock_dir(&self) -> Option<PathBuf> {
        let dir = self.bin.path().join("credential-migration-lock");
        Some(dir)
    }

    /// A computer that sandboxes commands, without toolchains, so no test
    /// reaches the network for a manifest or waits for the probe's trial
    /// command. A test that runs real commands asks the real probe with
    /// [`real_commands`].
    fn commands(&self) -> app_core::CommandHost {
        app_core::CommandHost::assumed(true)
    }
}

/// This computer's sandbox, as its probe answers, and its proxy, without
/// toolchains.
pub fn real_commands() -> app_core::CommandHost {
    app_core::CommandHost {
        probe: Arc::new(|| sandbox_status().clone()),
        ..app_core::CommandHost::system()
    }
}

/// Whether this computer can sandbox commands, probed once per test
/// process.
pub fn sandbox_status() -> &'static orb_runtime::SandboxStatus {
    static STATUS: std::sync::OnceLock<orb_runtime::SandboxStatus> = std::sync::OnceLock::new();
    STATUS.get_or_init(orb_runtime::probe)
}

/// Every file under `root`, with its bytes, sorted by relative path.
pub fn files_recursive(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &Path, folder: &Path, found: &mut Vec<(String, Vec<u8>)>) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let Ok(metadata) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if metadata.is_dir() {
                walk(root, &path, found);
            } else {
                found.push((relative, std::fs::read(&path).unwrap_or_default()));
            }
        }
    }
    let mut found = Vec::new();
    walk(root, root, &mut found);
    found.sort();
    found
}

/// A workspace folder with files, and the app data beside it.
pub struct Fixture {
    pub app_data: tempfile::TempDir,
    parent: tempfile::TempDir,
    pub root: PathBuf,
    /// Fails the test, at its end, for a check that failed on another
    /// thread.
    _checks: ChecksAtEnd,
}

thread_local! {
    static CHECKS: Arc<Mutex<Option<String>>> = Arc::default();
}

/// The checks a test makes in closures that the app runs on its own threads,
/// such as a provider's answers. A panic there ends the app's work and not
/// the test, which would pass. Make it on the test's thread, and drop it
/// there: [`Fixture`] does.
#[derive(Clone)]
pub struct Checks(Arc<Mutex<Option<String>>>);

impl Checks {
    pub fn of_this_test() -> Self {
        Self(CHECKS.with(Arc::clone))
    }

    /// Run `checked`, and note its panic for the test.
    pub fn run<T>(&self, checked: impl FnOnce() -> T) -> T {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(checked)).unwrap_or_else(|panic| {
            let why = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|why| (*why).to_owned()))
                .unwrap_or_default();
            self.0.lock().unwrap().get_or_insert(why);
            std::panic::resume_unwind(panic)
        })
    }
}

/// [`Checks`] that fail the test as they drop.
struct ChecksAtEnd(Checks);

impl Drop for ChecksAtEnd {
    fn drop(&mut self) {
        let failed = self.0.0.lock().unwrap().take();
        if let Some(why) = failed
            && !std::thread::panicking()
        {
            panic!("a check on another thread failed: {why}");
        }
    }
}

impl Fixture {
    /// A workspace named Garden holding `files`, as (path, bytes).
    pub fn new(files: &[(&str, &[u8])]) -> Self {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("Garden");
        std::fs::create_dir_all(&folder).unwrap();
        let workspace = WorkspaceService::new(app_data.path())
            .create(&folder)
            .unwrap();
        let root = PathBuf::from(workspace.root());
        drop(workspace);
        for (path, bytes) in files {
            write(&root, path, bytes);
        }
        Self {
            app_data,
            parent,
            root,
            _checks: ChecksAtEnd(Checks::of_this_test()),
        }
    }

    /// The workspace in `folder`, which the test made another way and keeps,
    /// with app data of its own.
    pub fn of(folder: &Path) -> Self {
        let app_data = tempfile::tempdir().unwrap();
        let workspace = WorkspaceService::new(app_data.path())
            .open_folder(folder)
            .unwrap();
        let root = PathBuf::from(workspace.root());
        Self {
            app_data,
            parent: tempfile::tempdir().unwrap(),
            root,
            _checks: ChecksAtEnd(Checks::of_this_test()),
        }
    }

    /// The app with this workspace open, using `system`.
    /// The app on the workspace, with a web that fails every call until a
    /// test sets up another, so no test reaches the network.
    pub fn app_with(&self, system: Arc<FakeSystem>) -> App {
        let mut app = App::launch_with(self.app_data.path(), system);
        app.set_web_client(Arc::new(app_core::web_client::OfflineWebClient));
        // Tests that want the daily suggestions run ask for it with
        // `check_suggestions`; other tests drive a scripted model one call
        // at a time.
        app.set_ai_suggestions_auto(false);
        settle(&mut app);
        assert!(app.workspace().is_some(), "the workspace didn't open");
        app
    }

    pub fn app(&self) -> App {
        self.app_with(FakeSystem::new())
    }

    /// A folder next to the workspace, outside it.
    pub fn outside(&self) -> PathBuf {
        let outside = self.parent.path().join("Outside");
        std::fs::create_dir_all(&outside).unwrap();
        outside
    }

    pub fn read(&self, relative: &str) -> Vec<u8> {
        std::fs::read(self.root.join(relative))
            .unwrap_or_else(|error| panic!("{relative} can't be read: {error}"))
    }

    pub fn exists(&self, relative: &str) -> bool {
        std::fs::symlink_metadata(self.root.join(relative)).is_ok()
    }

    /// Every file and folder under the workspace, outside `.noura`, with
    /// each file's bytes.
    pub fn snapshot(&self) -> Vec<(String, Option<Vec<u8>>)> {
        let mut found = Vec::new();
        walk(&self.root, &self.root, &mut found);
        found.sort();
        found
    }
}

fn walk(root: &Path, folder: &Path, found: &mut Vec<(String, Option<Vec<u8>>)>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let relative = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if relative == ".noura" {
            continue;
        }
        let metadata = std::fs::symlink_metadata(&path).unwrap();
        if metadata.is_dir() {
            found.push((relative, None));
            walk(root, &path, found);
        } else {
            found.push((relative, Some(std::fs::read(&path).unwrap_or_default())));
        }
    }
}

/// Moves `from` as another app would. Windows refuses for a moment while a
/// file inside, or a watcher, is still open.
pub fn rename_with_retry(from: &Path, to: &Path) {
    for attempt in 0.. {
        match std::fs::rename(from, to) {
            Ok(()) => return,
            Err(_) if attempt < 50 => std::thread::sleep(Duration::from_millis(100)),
            Err(error) => panic!("could not move {from:?}: {error}"),
        }
    }
}

pub fn write(root: &Path, relative: &str, bytes: &[u8]) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// Run `action` on another thread while this test holds the workspace's
/// write lock, call `meanwhile` once the action is waiting for the lock,
/// then let it go on. This stands in for another app changing the files
/// after Noura checked them and before it changes them. Under heavy load
/// `meanwhile` may run before Noura's own checks, which then catch it.
pub fn race<T: Send>(
    fixture: &Fixture,
    app: &mut App,
    action: impl FnOnce(&mut App) -> T + Send,
    meanwhile: impl FnOnce(),
) -> T {
    let lock_path = fixture
        .app_data
        .path()
        .join("workspaces")
        .join(app.workspace().unwrap().id())
        .join("workspace.lock");
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(lock_path)
        .unwrap();
    lock.lock().unwrap();
    std::thread::scope(|scope| {
        let running = scope.spawn(|| action(app));
        std::thread::sleep(Duration::from_millis(300));
        meanwhile();
        lock.unlock().unwrap();
        running.join().unwrap()
    })
}

/// The workspace's index files in the app data folder: the database
/// first, then its write-ahead log and shared memory.
pub fn index_files(fixture: &Fixture, app: &App) -> Vec<PathBuf> {
    let folder = fixture
        .app_data
        .path()
        .join("workspaces")
        .join(app.workspace().unwrap().id());
    ["index.sqlite", "index.sqlite-wal", "index.sqlite-shm"]
        .into_iter()
        .map(|name| folder.join(name))
        .collect()
}

/// Make `folder` refuse new files, or take them again, so a save in it
/// fails with a real permission error.
pub fn read_only(folder: &Path, read_only: bool) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if read_only { 0o555 } else { 0o755 };
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode)).unwrap();
    }
    #[cfg(windows)]
    {
        // Everyone, by its well-known SID, whatever the system's language.
        let change: &[&str] = if read_only {
            &["/deny", "*S-1-1-0:(OI)(CI)(WD,AD)"]
        } else {
            &["/remove:d", "*S-1-1-0"]
        };
        let status = std::process::Command::new("icacls")
            .arg(folder)
            .args(change)
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "icacls changed nothing on {folder:?}");
    }
}

/// Poll until every note save finishes.
pub fn settle_saves(app: &mut App) {
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(120));
    loop {
        app.poll();
        if !app.is_saving_notes() {
            return;
        }
        assert!(Instant::now() < deadline, "a note save never finished");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Hold the workspace's write lock, as another Noura process writing would,
/// until the returned file is unlocked or dropped. Writes wait meanwhile.
pub fn hold_writes(fixture: &Fixture, app: &App) -> std::fs::File {
    let lock_path = fixture
        .app_data
        .path()
        .join("workspaces")
        .join(app.workspace().unwrap().id())
        .join("workspace.lock");
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(lock_path)
        .unwrap();
    lock.lock().unwrap();
    lock
}

/// Open the file at `relative_path` from the file tree, as a click on its
/// row does, and return its tab. A file another app or a plugin just wrote
/// shows in the tree once the app hears of it, which a busy machine takes
/// a while to do, so this waits for its row.
pub fn open_from_tree(app: &mut App, relative_path: &str) -> app_core::TabId {
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(60));
    while !app.tree_mut().unwrap().select(relative_path) {
        assert!(
            Instant::now() < deadline,
            "{relative_path} never showed in the tree"
        );
        app.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
    let row = app.tree().unwrap().focused().unwrap();
    app.click_tree_row(row, app_core::OpenAs::Preview);
    let tab = app.active_tab().unwrap();
    assert_eq!(
        tab.file().map(|file| file.relative_path.as_str()),
        Some(relative_path)
    );
    tab.id()
}

/// Removes `file`. On Windows it stays in use for a moment after the app
/// that held it dropped, until the app's threads have ended.
pub fn remove_when_free(file: &Path) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while let Err(error) = std::fs::remove_file(file) {
        match error.kind() {
            std::io::ErrorKind::NotFound => return,
            _ if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            _ => panic!("{} stayed in use: {error}", file.display()),
        }
    }
}

/// Poll until `done` holds, for up to a minute on a fast machine, without
/// waiting for background work to finish first.
#[track_caller]
pub fn wait_until(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(60));
    loop {
        app.poll();
        if done(app) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting until {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Read `read` until `done` holds for what it returns, for up to a
/// minute on a fast machine, and return that. For backends that run on
/// threads of their own.
#[track_caller]
pub fn wait<T: std::fmt::Debug>(what: &str, read: impl Fn() -> T, done: impl Fn(&T) -> bool) -> T {
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(60));
    loop {
        let value = read();
        if done(&value) {
            return value;
        }
        assert!(Instant::now() < deadline, "{what} never came: {value:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Poll until background work finishes. A CI runner can take most of a
/// minute to compile a plugin.
pub fn settle(app: &mut App) {
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(120));
    loop {
        app.poll();
        if !app.is_busy() && !app.is_plugin_work_pending() && !app.is_listing() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "background work never finished: busy {}, plugin work pending {}, listing {}",
            app.is_busy(),
            app.is_plugin_work_pending(),
            app.is_listing()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The names of the visible tree rows, top to bottom.
pub fn rows(app: &App) -> Vec<String> {
    app.tree()
        .unwrap()
        .rows()
        .iter()
        .map(|row| row.name.clone())
        .collect()
}

/// The workspace path of the tree's current row.
pub fn current(app: &App) -> Option<String> {
    let tree = app.tree().unwrap();
    tree.focused()
        .map(|row| tree.rows()[row].relative_path.clone())
}

/// The workspace path of the open file.
pub fn document(app: &App) -> Option<String> {
    app.document().map(|file| file.relative_path.clone())
}

/// The stable ID in a managed file's frontmatter.
pub fn object_id(bytes: &[u8]) -> String {
    match local_core::parse_markdown("x.md", bytes) {
        local_core::ParsedMarkdown::Managed(object) => object.id,
        other => panic!("not a managed file: {other:?}"),
    }
}

/// A managed note's bytes with `id`, as Noura writes them today.
pub fn note(id_suffix: &str, body: &str) -> Vec<u8> {
    format!(
        "---\nid: note_{id_suffix}\ntype: note\ncolor: green\ncreated: 2026-10-20T10:00:00Z\n\
         updated: 2026-10-20T10:00:00Z\n---\n\n{body}"
    )
    .into_bytes()
}

/// Routes AI items to the test's AI credential store and sync items to
/// the computer's shared keychain.
struct FakeVault {
    ai: Arc<local_core::MemoryCredentials>,
    sync: Arc<dyn local_core::CredentialVault>,
    caldav: Arc<local_core::MemoryVault>,
}

impl local_core::CredentialVault for FakeVault {
    fn read(
        &self,
        kind: local_core::ServiceKind,
        service: &str,
        reference: &str,
    ) -> local_core::Result<Option<zeroize::Zeroizing<String>>> {
        match kind {
            local_core::ServiceKind::Ai => self.ai.read(kind, service, reference),
            local_core::ServiceKind::Sync => self.sync.read(kind, service, reference),
            local_core::ServiceKind::CalDav => self.caldav.read(kind, service, reference),
        }
    }

    fn write(
        &self,
        kind: local_core::ServiceKind,
        service: &str,
        reference: &str,
        value: &str,
    ) -> local_core::Result<()> {
        match kind {
            local_core::ServiceKind::Ai => self.ai.write(kind, service, reference, value),
            local_core::ServiceKind::Sync => self.sync.write(kind, service, reference, value),
            local_core::ServiceKind::CalDav => self.caldav.write(kind, service, reference, value),
        }
    }

    fn delete(
        &self,
        kind: local_core::ServiceKind,
        service: &str,
        reference: &str,
    ) -> local_core::Result<()> {
        match kind {
            local_core::ServiceKind::Ai => self.ai.delete(kind, service, reference),
            local_core::ServiceKind::Sync => self.sync.delete(kind, service, reference),
            local_core::ServiceKind::CalDav => self.caldav.delete(kind, service, reference),
        }
    }
}

/// The keychain of tests' computer: every profile on it shares the local
/// device key whose seeds repeat 0x5a, as the old test keychain did.
struct SeededSyncVault {
    inner: Arc<local_core::MemoryVault>,
}

impl local_core::CredentialVault for SeededSyncVault {
    fn read(
        &self,
        kind: local_core::ServiceKind,
        service: &str,
        reference: &str,
    ) -> local_core::Result<Option<zeroize::Zeroizing<String>>> {
        if let Some(value) = self.inner.read(kind, service, reference)? {
            return Ok(Some(value));
        }
        if kind == local_core::ServiceKind::Sync
            && service.starts_with("org.noura.sync.v2.")
            && reference == "noura.device.local"
        {
            return Ok(Some(zeroize::Zeroizing::new(format!(
                r#"{{"signing_seed":"{}","hpke_seed":"{}"}}"#,
                "5a".repeat(32),
                "a5".repeat(32)
            ))));
        }
        Ok(None)
    }

    fn write(
        &self,
        kind: local_core::ServiceKind,
        service: &str,
        reference: &str,
        value: &str,
    ) -> local_core::Result<()> {
        self.inner.write(kind, service, reference, value)
    }

    fn delete(
        &self,
        kind: local_core::ServiceKind,
        service: &str,
        reference: &str,
    ) -> local_core::Result<()> {
        self.inner.delete(kind, service, reference)
    }
}

fn seeded_sync_vault() -> Arc<dyn local_core::CredentialVault> {
    static VAULT: std::sync::OnceLock<Arc<dyn local_core::CredentialVault>> =
        std::sync::OnceLock::new();
    VAULT
        .get_or_init(|| {
            Arc::new(SeededSyncVault {
                inner: Arc::new(local_core::MemoryVault::new()),
            })
        })
        .clone()
}

/// Open the folders above `relative_path` and make its row current.
pub fn select(app: &mut App, relative_path: &str) {
    app.tree_mut().unwrap().select(relative_path);
}

/// The notice's title and message.
pub fn notice(app: &App) -> Option<(String, String)> {
    app.notice()
        .map(|notice| (notice.title.clone(), notice.message.clone()))
}

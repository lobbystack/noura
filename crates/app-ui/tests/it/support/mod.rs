//! Shared helpers for the UI tests.

#![allow(dead_code, reason = "each test file uses a different subset")]

pub mod files;
pub mod images;
pub mod kit;
pub mod orbs;
pub mod painted;
pub mod pane;
pub mod plugins;
pub mod scenes;
mod steps;
mod tree;

pub use steps::{Busy, idle, press, press_with, settle, step_until, wait_until};
pub use tree::{tree, unplaced};

use std::{
    collections::VecDeque,
    io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU8, Ordering},
    },
    time::{Duration, Instant},
};

use app_core::{App, Platform, System};
use app_ui::{Answer, FolderPicker, NouraUi};
use egui_kittest::Harness;

/// A folder picker that answers with folders queued by the test and records
/// the titles it was asked with.
#[derive(Clone, Default)]
pub struct FakePicker {
    answers: Arc<Mutex<VecDeque<Option<PathBuf>>>>,
    files: Arc<Mutex<VecDeque<Vec<PathBuf>>>>,
    pub titles: Arc<Mutex<Vec<String>>>,
    /// Leave each dialog open: the test answers it itself.
    pub open: Arc<Mutex<Option<Vec<Answer>>>>,
}

impl FakePicker {
    pub fn answer(&self, folder: Option<&Path>) {
        self.answers
            .lock()
            .unwrap()
            .push_back(folder.map(Path::to_owned));
    }
}

impl FakePicker {
    pub fn answer_files(&self, files: &[PathBuf]) {
        self.files.lock().unwrap().push_back(files.to_vec());
    }

    fn show(&self, title: &str, answer: Answer, paths: impl FnOnce() -> Vec<PathBuf>) {
        self.titles.lock().unwrap().push(title.to_owned());
        match &mut *self.open.lock().unwrap() {
            Some(open) => open.push(answer),
            None => answer.send(paths()),
        }
    }
}

impl FolderPicker for FakePicker {
    fn pick_files(&mut self, title: &str, answer: Answer) {
        self.show(title, answer, || {
            self.files.lock().unwrap().pop_front().unwrap_or_default()
        });
    }

    fn pick_folder(&mut self, title: &str, answer: Answer) {
        self.show(title, answer, || {
            let folder = self.answers.lock().unwrap().pop_front().flatten();
            folder.into_iter().collect()
        });
    }
}

pub fn harness(app_data: &Path, picker: FakePicker) -> Harness<'static, NouraUi> {
    harness_with(app_data, picker, FakeSystem::new(Platform::current()))
}

pub fn harness_with(
    app_data: &Path,
    picker: FakePicker,
    system: Arc<FakeSystem>,
) -> Harness<'static, NouraUi> {
    harness_on(app_data, picker, system, |_| {})
}

/// A harness whose app runs `register` first, such as to add test pages
/// to the rail.
pub fn harness_registering(
    app_data: &Path,
    picker: FakePicker,
    register: impl FnOnce(&mut App),
) -> Harness<'static, NouraUi> {
    harness_on(
        app_data,
        picker,
        FakeSystem::new(Platform::current()),
        register,
    )
}

/// A harness whose app uses `system`, after `register` runs. On macOS,
/// as for [`harness_for`], shortcut symbols such as ⌘ draw without the
/// system's fonts.
pub fn harness_on(
    app_data: &Path,
    picker: FakePicker,
    system: Arc<FakeSystem>,
    register: impl FnOnce(&mut App),
) -> Harness<'static, NouraUi> {
    let platform = system.platform;
    let mut app = App::launch_with(app_data, system);
    // No test reaches the network: a web search or page read fails.
    app.set_web_client(Arc::new(app_core::web_client::OfflineWebClient));
    // A test that wants the daily suggestions run turns it on itself;
    // most drive a scripted model one call at a time.
    app.set_ai_suggestions_auto(false);
    register(&mut app);
    test_window(app, platform, picker, ())
}

/// A harness drawing `app` on `platform` as the tests draw it, which
/// keeps `keep`, such as the folders the app reads, as long as it lives.
pub fn test_window(
    app: App,
    platform: Platform,
    picker: FakePicker,
    keep: impl Sized + 'static,
) -> Harness<'static, NouraUi> {
    let ui = NouraUi::new(app, Box::new(picker));
    let mut builder = builder();
    if platform == Platform::MacOs {
        builder = builder.allow_missing_glyphs();
    }
    builder.build_ui_state(
        move |ui, state: &mut NouraUi| {
            let _ = &keep;
            state.ui(ui);
        },
        ui,
    )
}

/// A harness whose app believes it runs on `platform`, after `register`
/// adds test commands or pages. macOS draws shortcuts with symbols such
/// as ⌘, which egui's bundled fonts lack; the desktop app finds them in
/// the system's fonts, which kittest doesn't load.
pub fn harness_for(
    app_data: &Path,
    platform: Platform,
    register: impl FnOnce(&mut App),
) -> Harness<'static, NouraUi> {
    let mut app = App::launch_with(app_data, FakeSystem::new(platform));
    register(&mut app);
    let ui = NouraUi::new(app, Box::new(FakePicker::default()));
    builder()
        .allow_missing_glyphs()
        .build_ui_state(|ui, state: &mut NouraUi| state.ui(ui), ui)
}

/// A 1000 by 900 window on `app`, as the Settings tests draw it: it opens
/// Settings at `section` when given, settles, and names every control it
/// shows.
#[track_caller]
pub fn settings_window(
    mut app: App,
    section: Option<&str>,
    picker: FakePicker,
) -> Harness<'static, NouraUi> {
    if let Some(section) = section {
        app.open_settings_at(section);
    }
    let ui = NouraUi::new(app, Box::new(picker));
    let mut harness = Harness::builder()
        .with_size([1000.0, 900.0])
        .build_ui_state(|ui, state: &mut NouraUi| state.ui(ui), ui);
    harness.run();
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    harness
}

/// Draw `state` across the whole window, as eframe does. kittest's own
/// root keeps an 8-point margin around the app.
pub fn edge_to_edge(ui: &mut egui::Ui, state: &mut NouraUi) {
    let window = ui.ctx().viewport_rect();
    let mut root = ui.new_child(egui::UiBuilder::new().max_rect(window));
    state.ui(&mut root);
}

/// A window on `platform` drawn edge to edge, as [`edge_to_edge`] does.
pub fn harness_edge_to_edge(app_data: &Path, platform: Platform) -> Harness<'static, NouraUi> {
    let app = App::launch_with(app_data, FakeSystem::new(platform));
    let ui = NouraUi::new(app, Box::new(FakePicker::default()));
    builder()
        .allow_missing_glyphs()
        .build_ui_state(edge_to_edge, ui)
}

/// A harness of the window's size. The watch thread announces each change
/// to the files, Noura's own included, a moment after it lands, and the
/// window draws once more to show it, so a run may take a few more frames
/// than kittest's default allows.
pub fn builder() -> egui_kittest::HarnessBuilder<NouraUi> {
    Harness::builder()
        .with_size([1000.0, 700.0])
        .with_max_steps(32)
}

/// The recording indicator and the speakers, in memory for UI tests.
pub struct FakeSignals {
    indicator_available: std::sync::atomic::AtomicBool,
    shown: Mutex<Vec<speech::signals::Sight>>,
    played: Mutex<Vec<(speech::signals::SoundVoice, speech::signals::Sound)>>,
}

impl Default for FakeSignals {
    fn default() -> Self {
        Self {
            indicator_available: std::sync::atomic::AtomicBool::new(false),
            shown: Mutex::new(Vec::new()),
            played: Mutex::new(Vec::new()),
        }
    }
}

impl FakeSignals {
    pub fn set_indicator_available(&self, available: bool) {
        self.indicator_available.store(available, Ordering::SeqCst);
    }

    pub fn shown(&self) -> Vec<speech::signals::Sight> {
        self.shown.lock().unwrap().clone()
    }

    pub fn played(&self) -> Vec<(speech::signals::SoundVoice, speech::signals::Sound)> {
        self.played.lock().unwrap().clone()
    }
}

impl speech::signals::Indicator for FakeSignals {
    fn available(&self) -> bool {
        self.indicator_available.load(Ordering::SeqCst)
    }

    fn show(&self, sights: speech::signals::Sights) {
        if let Some(sight) = sights() {
            self.shown.lock().unwrap().push(sight);
        }
    }

    fn announce(&self, _: Option<speech::signals::Message>) {}
}

impl speech::signals::Player for FakeSignals {
    fn play(&self, voice: speech::signals::SoundVoice, sound: speech::signals::Sound) {
        self.played.lock().unwrap().push((voice, sound));
    }

    fn length(&self, _: speech::signals::SoundVoice, _: speech::signals::Sound) -> Duration {
        Duration::from_millis(300)
    }

    fn over_bluetooth(&self) -> bool {
        false
    }
}

/// A system that records what Noura asks of it. Its trash refuses, so
/// trashed items land in the workspace's trash folder, where tests can
/// find them. Its clock says 9 am until a test sets another hour, in
/// Toronto's time zone, and it formats dates and times in US English.
/// Plugins read this computer's clock until a test stops it.
pub struct FakeSystem {
    platform: Platform,
    pub calls: Mutex<Vec<String>>,
    hour: AtomicU8,
    /// Whether the trash takes files, by deleting them, instead of refusing.
    pub trash_works: std::sync::atomic::AtomicBool,
    now: Mutex<Option<jiff::Timestamp>>,
    /// The locale people chose on the computer.
    pub locale: Mutex<String>,
    /// Keys the AI providers' settings save, in memory, so no test reaches
    /// this computer's credential store.
    pub credentials: Arc<app_core::MemoryCredentials>,
    /// Where speech models download from, so no test reaches Hugging
    /// Face. The default refuses every connection.
    pub speech_endpoint: Mutex<String>,
    /// The microphone and the speech engine a recording hears through.
    pub audio: Arc<speech::audio::FakeAudio>,
    pub engine: Arc<speech::engine::FakeEngine>,
    /// The recording indicator and sound player for tests.
    pub signals: Arc<FakeSignals>,
    /// The account's Documents folder.
    pub documents: Mutex<Option<PathBuf>>,
    /// The account's home folder.
    pub home: Mutex<Option<PathBuf>>,
}

impl FakeSystem {
    pub fn new(platform: Platform) -> Arc<Self> {
        Arc::new(Self {
            platform,
            calls: Mutex::new(Vec::new()),
            hour: AtomicU8::new(9),
            trash_works: false.into(),
            now: Mutex::new(None),
            locale: Mutex::new("en-US".to_owned()),
            credentials: Arc::new(app_core::MemoryCredentials::new()),
            speech_endpoint: Mutex::new("http://127.0.0.1:9".to_owned()),
            audio: speech::audio::FakeAudio::new(),
            engine: Arc::default(),
            signals: Arc::new(FakeSignals::default()),
            documents: Mutex::new(None),
            home: Mutex::new(None),
        })
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    /// Set the system's clock to `hour` o'clock.
    pub fn set_hour(&self, hour: u8) {
        self.hour.store(hour, Ordering::SeqCst);
    }

    /// Stop the clock plugins read at `instant`, an RFC 3339 instant.
    pub fn set_now(&self, instant: &str) {
        *self.now.lock().unwrap() = Some(instant.parse().unwrap());
    }

    fn record(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }
}

impl System for FakeSystem {
    fn platform(&self) -> Platform {
        self.platform
    }

    fn home_folder(&self) -> Option<PathBuf> {
        self.home.lock().unwrap().clone()
    }

    fn documents_folder(&self) -> Option<PathBuf> {
        self.documents.lock().unwrap().clone()
    }

    /// A computer that sandboxes commands, without the probe's trial
    /// command or toolchains: no screen test runs a command.
    fn commands(&self) -> app_core::CommandHost {
        app_core::CommandHost::assumed(true)
    }

    fn speech_devices(&self) -> app_core::SpeechDevices {
        app_core::SpeechDevices {
            download_endpoint: self.speech_endpoint.lock().unwrap().clone(),
            audio: Arc::new(speech::audio::FakeBackend(self.audio.clone())),
            engine: self.engine.clone(),
            indicator: self.signals.clone(),
            player: self.signals.clone(),
            ..app_core::SpeechDevices::fake()
        }
    }

    fn has_trash(&self) -> bool {
        true
    }

    fn trash(&self, path: &Path) -> io::Result<()> {
        self.record(format!("trash {}", path.display()));
        if self.trash_works.load(Ordering::SeqCst) {
            return std::fs::remove_file(path);
        }
        Err(io::Error::other("the fake trash refuses"))
    }

    fn reveal(&self, path: &Path) -> io::Result<()> {
        self.record(format!("reveal {}", path.display()));
        Ok(())
    }

    fn open_folder(&self, folder: &Path) -> io::Result<()> {
        self.record(format!("open {}", folder.display()));
        Ok(())
    }

    fn open_terminal(&self, folder: &Path) -> io::Result<()> {
        self.record(format!("terminal {}", folder.display()));
        Ok(())
    }

    fn copy_text(&self, text: &str) {
        self.record(format!("copy {text}"));
    }

    fn copy_image(&self, image: &app_core::ClipboardImage) {
        let [width, height] = image.size;
        self.record(format!("copy image {width}x{height}"));
    }

    fn open_url(&self, url: &str) -> io::Result<()> {
        self.record(format!("browse {url}"));
        Ok(())
    }

    fn open_file(&self, path: &Path) -> io::Result<()> {
        self.record(format!("open file {}", path.display()));
        Ok(())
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

    /// Toronto's rules, whatever zone the machine running the tests is in.
    fn time_zone(&self) -> jiff::tz::TimeZone {
        jiff::tz::TimeZone::posix("EST5EDT,M3.2.0,M11.1.0").expect("a valid POSIX time zone")
    }

    fn locale(&self) -> Option<String> {
        Some(self.locale.lock().unwrap().clone())
    }

    fn credential_vault(&self) -> Arc<dyn app_core::CredentialVault> {
        self.credentials.clone()
    }

    fn credential_migration_lock_dir(&self) -> Option<PathBuf> {
        Some(std::env::temp_dir().join("noura-app-ui-credential-locks"))
    }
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

/// An app on the workspace `app_data` opens at launch, once it opened.
pub fn launched(app_data: &Path) -> App {
    let mut app = App::launch(app_data);
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(120));
    while app.is_busy() || app.workspace().is_none() {
        app.poll();
        assert!(Instant::now() < deadline, "the workspace didn't open");
        std::thread::sleep(Duration::from_millis(5));
    }
    app
}

/// Set up the provider Local in the app data, before the harness starts.
pub fn set_up_provider(app_data: &Path) {
    launched(app_data)
        .save_ai_provider(app_core::AiProviderInput {
            id: None,
            name: "Local".into(),
            kind: "ollama".into(),
            model: "llama3".into(),
            endpoint: None,
            enabled: true,
            key: None,
            context_window: None,
            shown_models: None,
            hidden_models: None,
        })
        .unwrap();
}

/// An MCP probe that answers as told, after a moment.
pub struct FakeProbe(pub Result<String, String>);

impl app_core::McpProbe for FakeProbe {
    fn test(&self, _: &Path, _: &[std::ffi::OsString], _: Duration) -> Result<String, String> {
        std::thread::sleep(Duration::from_millis(50));
        self.0.clone()
    }
}

pub fn create_workspace(app_data: &Path, folder: &Path) -> String {
    std::fs::create_dir_all(folder).unwrap();
    app_core::WorkspaceService::new(app_data)
        .create(folder)
        .unwrap()
        .id()
        .to_owned()
}

/// Where the `nth` character of the first `needle` in the note drew, from
/// the text runs the editor reports to assistive technology.
pub fn point_at(harness: &Harness<'static, NouraUi>, needle: &str, nth: usize) -> egui::Pos2 {
    use egui::accesskit::Role;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Note text");
    let text = note.value().expect("the note reports its text");
    let target = text.find(needle).expect("the note holds the needle")
        + needle
            .char_indices()
            .nth(nth)
            .expect("the needle is long enough")
            .0;
    let mut run_start = 0;
    for run in note.children() {
        let run = run.accesskit_node();
        let data = run.data();
        if data.role() != Role::TextRun {
            continue;
        }
        let value = data.value().unwrap_or_default();
        let mut at = run_start;
        for (index, length) in data.character_lengths().iter().enumerate() {
            if target < at + usize::from(*length) {
                let bounds = data.bounds().expect("the run drew");
                let left = data.character_positions().expect("the run drew")[index];
                let width = data.character_widths().expect("the run drew")[index];
                assert!(width > 0.0, "{needle:?} drew nothing at {nth}");
                return egui::Pos2::new(
                    bounds.x0 as f32 + left + width / 2.0,
                    ((bounds.y0 + bounds.y1) / 2.0) as f32,
                );
            }
            at += usize::from(*length);
        }
        run_start += value.len();
    }
    panic!("no text run holds {needle:?}");
}

/// The keychain of the one computer the tests run on: every app a test
/// launches, in this process or another, holds the same device key, as
/// a computer keeps its key from one launch to the next.
pub fn device_secrets() -> app_core::sync::Secrets {
    static SECRETS: std::sync::OnceLock<Arc<app_core::MemorySecrets>> = std::sync::OnceLock::new();
    SECRETS
        .get_or_init(|| {
            let store = app_core::MemorySecrets::new();
            app_core::grants::testing::keep_local_seed(&store, 0x5a);
            Arc::new(store)
        })
        .clone()
}

/// What you typed in a message the model read, without the line before it
/// that says when you sent it.
pub fn typed(text: &str) -> &str {
    match text.split_once("]\n") {
        Some((sent, typed)) if sent.starts_with("[Sent ") => typed,
        _ => text,
    }
}

//! Speech for plugins (ADR 0006): the `speech`, `recording-signals`,
//! `global-shortcuts`,
//! `paste` and `menu-bar` interfaces, served from the kernel's speech
//! service in `crates/speech`, and the kernel events that answer them.
//!
//! Every window shares one [`SpeechKernel`]. Its recordings, models and
//! choices live in `speech` under the app data folder, never in the
//! workspace. A shortcut press, a menu item you choose and the microphone
//! reach the running plugin that declared them as kernel events, which
//! count as something you did, so the plugin may paste in answer. Noura
//! opens one workspace at a time, so "the last-used workspace that has
//! the plugin on" is the open workspace when the plugin runs in it.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use parking_lot::Mutex;
use plugin_host::{
    Capability, KernelEvent, MenuBarEntry, MenuBarService, MicrophoneUse, Notification,
    NotificationChoice, NotificationService, PasteMethod, PasteService, Recording,
    RecordingOptions, RecordingOutcome, RecordingSignals, RecordingSignalsService, RecordingState,
    ServiceError, ShortcutDeclaration, ShortcutService, ShortcutState, SignalPosition,
    SpeechChannel, SpeechMicrophone, SpeechModel, SpeechPreferences, SpeechSegment, SpeechService,
    SpeechSource, WorkspacePath,
};
use speech::audio::{AudioBackend, FakeAudio, FakeBackend, Source};
use speech::engine::{Engine, FakeEngine};
use speech::paste::Paster;
use speech::recording::{Change, State};
use speech::signals::{
    Choice, DictationSound, Indicator, NoIndicator, NoPlayer, Outcome, Player, Position,
};
use speech::state::PluginSpeech;
use speech::{Event, Speech, SpeechConfig, SpeechError};

use crate::Workspace;
use crate::plugins::navigation::Navigator;

/// The devices speech runs on: the real ones in the desktop app, fakes
/// that record nothing elsewhere.
pub struct SpeechDevices {
    pub engine: Arc<dyn Engine>,
    pub audio: Arc<dyn AudioBackend>,
    pub paster: Arc<dyn Paster>,
    /// The window above every app that shows a recording.
    pub indicator: Arc<dyn Indicator>,
    /// Where a recording's sounds play.
    pub player: Arc<dyn Player>,
    /// How often to check whether another app turned the microphone on.
    pub microphone_watch: Option<Duration>,
    /// The system's notification center.
    pub notifier: Arc<dyn Notifier>,
    /// Where models download from: Hugging Face, or a local server in
    /// tests.
    pub download_endpoint: String,
}

/// A notification as the system shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemNotification {
    /// Unique on this computer: the plugin's ID, a slash, then the
    /// notification's ID.
    pub key: String,
    pub title: String,
    pub body: String,
    /// Each action's ID and label.
    pub actions: Vec<(String, String)>,
}

/// Called with the action you chose, or `None` when you chose the
/// notification itself. It may run on any thread.
pub type NotificationChosen = Arc<dyn Fn(Option<String>) + Send + Sync>;

/// The system's notification center.
pub trait Notifier: Send + Sync {
    /// Show `notification` in place of any with its key.
    fn show(
        &self,
        notification: SystemNotification,
        chosen: NotificationChosen,
    ) -> Result<(), String>;
    /// Take away the notification with this key, if it still shows.
    fn withdraw(&self, key: &str);
    /// Ask the system for permission to show notifications, where it
    /// asks for one, as when you start your first run. The system asks
    /// you once; later calls change nothing.
    fn request_permission(&self) {}
    /// Schedule `notification` for OS-level delivery at `at` (even if Noura is
    /// closed before `at`).
    fn schedule(
        &self,
        _notification: SystemNotification,
        _at: SystemTime,
        _chosen: NotificationChosen,
    ) -> Result<(), String> {
        Ok(())
    }
    /// Whether this platform supports OS-level scheduled delivery while closed.
    fn supports_scheduled(&self) -> bool {
        false
    }
}

/// A notification center that shows nothing.
pub struct NoNotifier;

impl Notifier for NoNotifier {
    fn show(&self, _: SystemNotification, _: NotificationChosen) -> Result<(), String> {
        Ok(())
    }

    fn withdraw(&self, _: &str) {}
}

impl SpeechDevices {
    /// Devices that hear nothing, for tests and other clients.
    pub fn fake() -> Self {
        Self {
            engine: Arc::new(FakeEngine::default()),
            audio: Arc::new(FakeBackend(FakeAudio::new())),
            paster: Arc::new(NoPaste),
            indicator: Arc::new(NoIndicator),
            player: Arc::new(NoPlayer),
            microphone_watch: None,
            notifier: Arc::new(NoNotifier),
            download_endpoint: speech::download::HUGGING_FACE.to_owned(),
        }
    }
}

/// A paster that refuses, where Noura can't press keys.
pub struct NoPaste;

impl Paster for NoPaste {
    fn paste(&self, _text: &str, _typing: bool) -> speech::Result<()> {
        Err(SpeechError::failed(
            "paste_unavailable",
            "Noura can't paste here.",
        ))
    }

    fn copy(&self, _text: &str) -> speech::Result<()> {
        Err(SpeechError::failed(
            "paste_unavailable",
            "Noura can't copy here.",
        ))
    }
}

/// A shortcut a running plugin declared, with the keys it answers to now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalShortcut {
    pub plugin: String,
    pub id: String,
    pub title: String,
    pub keys: String,
    /// The keys the manifest declares.
    pub declared: String,
}

/// One plugin's menu bar entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuBarItems {
    pub plugin: String,
    pub entries: Vec<MenuBarEntry>,
}

/// A notification that the operating system did not show (such as when
/// notification permission is denied), queued to show as an in-app notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FallbackNotice {
    pub(crate) title: String,
    pub(crate) body: String,
}

/// What windows read and plugins reach: the speech service, the menu bar
/// entries and the shortcuts the system took.
pub(crate) struct SpeechKernel {
    /// This kernel, for what a notification calls back.
    this: std::sync::Weak<Self>,
    pub(crate) speech: Arc<Speech>,
    menus: Mutex<BTreeMap<String, Vec<MenuBarEntry>>>,
    registered: Mutex<BTreeMap<(String, String), bool>>,
    /// The window recording new keys for a shortcut in Settings, while
    /// the system's shortcuts wait so the keys reach Settings.
    recording: Mutex<Option<crate::session::WindowKey>>,
    /// Kernel events for plugins, and plugins to draw again, until the
    /// plugin service takes them.
    pending: Mutex<Vec<(String, Option<KernelEvent>)>>,
    /// Counts the changes Settings and the menu bar show.
    version: AtomicU64,
    notifier: Arc<dyn Notifier>,
    /// The keys of the notifications each plugin showed.
    notified: Mutex<BTreeMap<String, Vec<String>>>,
    /// The notification of each plugin that waits for its time.
    waiting: Mutex<BTreeMap<String, Waiting>>,
    /// Scheduled reminders coordinator for plugins with the `reminders`
    /// capability.
    reminders: Arc<crate::reminders::ReminderScheduler>,
    /// Notifications that couldn't be delivered by the OS notifier and should
    /// be surfaced as in-app notices.
    fallback_notices: Mutex<Vec<FallbackNotice>>,
    /// Where shortcut times count from.
    epoch: std::time::Instant,
    wake: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

/// A plugin's notification that waits for its time. The computer's clock
/// tells when, so one whose time passed while the computer slept shows
/// when it wakes.
struct Waiting {
    notification: Notification,
    at: SystemTime,
}

impl SpeechKernel {
    pub(crate) fn new(
        app_data: &std::path::Path,
        devices: SpeechDevices,
        languages: Arc<dyn Fn() -> Vec<String> + Send + Sync>,
    ) -> Arc<Self> {
        let speech = Speech::open(SpeechConfig {
            folder: app_data.join("speech"),
            engine: devices.engine,
            audio: devices.audio,
            paster: devices.paster,
            indicator: devices.indicator,
            player: devices.player,
            catalog: speech::catalog::catalog(),
            languages,
            download: speech::download::DownloadOptions {
                endpoint: devices.download_endpoint,
                ..speech::download::DownloadOptions::default()
            },
            microphone_watch: devices.microphone_watch,
        });
        if !speech.has_saved_sound() && legacy_dictation_sounds_disabled(app_data) {
            let _ = speech.set_sound(DictationSound::Off);
        }
        let notifier = devices.notifier;
        let reminders_dir = app_data.join("reminders");
        let kernel = Arc::new_cyclic(|this: &std::sync::Weak<Self>| {
            let wake_this = this.clone();
            let reminders = crate::reminders::ReminderScheduler::new(
                reminders_dir,
                notifier.clone(),
                Arc::new(move || {
                    if let Some(kernel) = wake_this.upgrade() {
                        kernel.wake();
                    }
                }),
            );
            Self {
                this: this.clone(),
                speech,
                menus: Mutex::new(BTreeMap::new()),
                registered: Mutex::new(BTreeMap::new()),
                recording: Mutex::new(None),
                pending: Mutex::new(Vec::new()),
                version: AtomicU64::new(0),
                notifier,
                notified: Mutex::new(BTreeMap::new()),
                waiting: Mutex::new(BTreeMap::new()),
                reminders,
                fallback_notices: Mutex::new(Vec::new()),
                epoch: std::time::Instant::now(),
                wake: Mutex::new(None),
            }
        });
        let weak = Arc::downgrade(&kernel);
        kernel.speech.subscribe(move |event| {
            if let Some(kernel) = weak.upgrade() {
                kernel.heard(event);
            }
        });
        // A plugin that records draws again each second, so its timer
        // moves, and a notification that waited for its time shows.
        let weak = Arc::downgrade(&kernel);
        let _ = std::thread::Builder::new()
            .name("noura-plugin-tick".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_secs(1));
                    let Some(kernel) = weak.upgrade() else {
                        return;
                    };
                    let now = SystemTime::now();
                    kernel.show_due(now);
                    kernel.reminders.tick(now, crate::i18n::Lang::En);
                    let recording = kernel.speech.recording_plugins();
                    if recording.is_empty() {
                        continue;
                    }
                    kernel
                        .pending
                        .lock()
                        .extend(recording.into_iter().map(|plugin| (plugin, None)));
                    kernel.wake();
                }
            });
        kernel
    }

    pub(crate) fn set_wake(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        *self.wake.lock() = Some(wake);
    }

    fn wake(&self) {
        let wake = self.wake.lock().clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    pub(crate) fn changed(&self) {
        self.version.fetch_add(1, Ordering::SeqCst);
        self.wake();
    }

    /// The models or the recommendation changed: Settings and every plugin
    /// that holds `speech` draw again.
    pub(crate) fn models_changed(&self) {
        self.pending.lock().push((String::new(), None));
        self.changed();
    }

    pub(crate) fn version(&self) -> u64 {
        self.version.load(Ordering::SeqCst)
    }

    fn heard(&self, event: Event) {
        match event {
            Event::Recording { plugin, id, change } => {
                let event = (change == Change::State).then_some(KernelEvent::RecordingChanged(id));
                self.pending.lock().push((plugin, event));
            }
            Event::MicrophoneInUse(on) => {
                let event = if on {
                    KernelEvent::MicrophoneInUse(MicrophoneUse { app: None })
                } else {
                    KernelEvent::MicrophoneFree
                };
                // Every plugin that holds `speech` hears it.
                self.pending.lock().push((String::new(), Some(event)));
            }
            Event::Models => {
                self.models_changed();
            }
        }
        self.wake();
    }

    /// Take the queued events, and plugins to draw again (`None`).
    pub(crate) fn take(&self) -> Vec<(String, Option<KernelEvent>)> {
        std::mem::take(&mut *self.pending.lock())
    }

    /// Take any notifications that couldn't be delivered by the OS notifier
    /// so the app can surface them as in-app notices.
    pub(crate) fn take_fallback_notices(&self) -> Vec<FallbackNotice> {
        std::mem::take(&mut *self.fallback_notices.lock())
    }

    /// Milliseconds from Noura's start to `at`, for shortcut events.
    pub(crate) fn since_start(&self, at: std::time::Instant) -> u64 {
        u64::try_from(at.saturating_duration_since(self.epoch).as_millis()).unwrap_or(u64::MAX)
    }

    /// The plugin `plugin` stopped: its recordings, menu entries and
    /// notifications go.
    pub(crate) fn forget_plugin(&self, plugin: &str) {
        self.speech.forget_plugin(plugin);
        self.reminders.forget_plugin(plugin);
        self.waiting.lock().remove(plugin);
        for key in self.notified.lock().remove(plugin).unwrap_or_default() {
            self.notifier.withdraw(&key);
        }
        if self.menus.lock().remove(plugin).is_some() {
            self.changed();
        }
        self.registered
            .lock()
            .retain(|(owner, _), _| owner != plugin);
    }

    /// The scheduled reminders coordinator shared by running plugins.
    pub(crate) fn reminders(&self) -> Arc<crate::reminders::ReminderScheduler> {
        self.reminders.clone()
    }

    pub(crate) fn menus(&self) -> Vec<MenuBarItems> {
        let mut menus: Vec<MenuBarItems> = self
            .menus
            .lock()
            .iter()
            .map(|(plugin, entries)| MenuBarItems {
                plugin: plugin.clone(),
                entries: entries.clone(),
            })
            .collect();
        menus.sort_by(|a, b| tray_plugin_order(&a.plugin).cmp(&tray_plugin_order(&b.plugin)));
        menus
    }

    pub(crate) fn set_registered(&self, plugin: &str, id: &str, registered: bool) {
        let before = self
            .registered
            .lock()
            .insert((plugin.to_owned(), id.to_owned()), registered);
        // Settings says when the system refused a shortcut's keys.
        if before != Some(registered) {
            self.changed();
        }
    }

    /// Whether the system took the keys of `plugin`'s shortcut `id`, once
    /// the desktop app asked it.
    pub(crate) fn registered(&self, plugin: &str, id: &str) -> Option<bool> {
        self.registered
            .lock()
            .get(&(plugin.to_owned(), id.to_owned()))
            .copied()
    }

    /// The window recording new keys for a shortcut, if one is.
    pub(crate) fn recording(&self) -> Option<crate::session::WindowKey> {
        *self.recording.lock()
    }

    /// Let `window` record keys, or with `None` stop whichever window
    /// recorded. The desktop app sets the system's shortcuts aside
    /// meanwhile.
    pub(crate) fn set_recording(&self, window: Option<crate::session::WindowKey>) {
        let mut recording = self.recording.lock();
        if *recording != window {
            *recording = window;
            drop(recording);
            self.changed();
        }
    }

    /// The services one plugin reaches.
    pub(crate) fn services(
        self: &Arc<Self>,
        plugin: &str,
        shortcuts: Vec<ShortcutDeclaration>,
        navigator: Arc<Navigator>,
        workspace: Arc<Workspace>,
    ) -> PluginSpeechServices {
        let access = Arc::new(Access {
            plugin: plugin.to_owned(),
            kernel: self.clone(),
            shortcuts,
            navigator,
            workspace,
        });
        PluginSpeechServices {
            speech: access.clone(),
            signals: access.clone(),
            shortcuts: access.clone(),
            paste: access.clone(),
            menu_bar: access.clone(),
            notifications: access,
        }
    }
}

/// The services of one plugin.
pub(crate) struct PluginSpeechServices {
    pub(crate) speech: Arc<dyn SpeechService>,
    pub(crate) signals: Arc<dyn RecordingSignalsService>,
    pub(crate) shortcuts: Arc<dyn ShortcutService>,
    pub(crate) paste: Arc<dyn PasteService>,
    pub(crate) menu_bar: Arc<dyn MenuBarService>,
    pub(crate) notifications: Arc<dyn NotificationService>,
}

/// The shortcuts `approved` grants.
pub(crate) fn approved_shortcuts(approved: &[Capability]) -> Vec<ShortcutDeclaration> {
    Capability::shortcuts(approved)
}

struct Access {
    plugin: String,
    kernel: Arc<SpeechKernel>,
    shortcuts: Vec<ShortcutDeclaration>,
    navigator: Arc<Navigator>,
    workspace: Arc<Workspace>,
}

fn service_error(error: SpeechError) -> ServiceError {
    match error.code.as_str() {
        "not_found" => ServiceError::NotFound(error.message),
        _ => ServiceError::Failed(error.message),
    }
}

fn channel(source: Source) -> SpeechChannel {
    match source {
        Source::Microphone => SpeechChannel::Me,
        Source::SystemAudio => SpeechChannel::Others,
    }
}

fn segment(segment: &speech::recording::Segment) -> SpeechSegment {
    SpeechSegment {
        channel: channel(segment.channel),
        start_ms: segment.start_ms,
        end_ms: segment.end_ms,
        text: segment.text.clone(),
    }
}

/// What a recording hears, each source once.
fn sources(options: &RecordingOptions) -> Vec<Source> {
    let mut sources: Vec<Source> = options
        .sources
        .iter()
        .map(|source| match source {
            SpeechSource::Microphone => Source::Microphone,
            SpeechSource::SystemAudio => Source::SystemAudio,
        })
        .collect();
    sources.sort();
    sources.dedup();
    sources
}

fn choice(signals: &RecordingSignals) -> Choice {
    Choice {
        indicator: signals.indicator.map(|position| match position {
            SignalPosition::Top => Position::Top,
            SignalPosition::Bottom => Position::Bottom,
        }),
        sounds: signals.sounds,
    }
}

impl SpeechService for Access {
    fn models(&self) -> Result<Vec<SpeechModel>, ServiceError> {
        let language = self.kernel.speech.preferences(&self.plugin).language;
        Ok(self
            .kernel
            .speech
            .models(language.as_deref())
            .into_iter()
            .map(|row| SpeechModel {
                id: row.model.id.clone(),
                name: row.model.name.clone(),
                description: row.model.description.clone(),
                languages: row.model.languages.clone(),
                size: row.model.file.size,
                streaming: row.model.streaming,
                translation: row.model.translation,
                downloaded: row.downloaded,
                recommended: row.recommended,
            })
            .collect())
    }

    fn microphones(&self) -> Result<Vec<SpeechMicrophone>, ServiceError> {
        Ok(self
            .kernel
            .speech
            .microphones()
            .map_err(service_error)?
            .into_iter()
            .map(|microphone| SpeechMicrophone {
                id: microphone.id,
                name: microphone.name,
                is_default: microphone.is_default,
            })
            .collect())
    }

    fn preferences(&self) -> Result<SpeechPreferences, ServiceError> {
        let preferences = self.kernel.speech.preferences(&self.plugin);
        Ok(SpeechPreferences {
            model: preferences.model,
            microphone: preferences.microphone,
            system_audio: preferences.system_audio,
            language: preferences.language,
        })
    }

    fn set_preferences(&self, preferences: SpeechPreferences) -> Result<(), ServiceError> {
        self.kernel
            .speech
            .set_preferences(
                &self.plugin,
                PluginSpeech {
                    model: preferences.model,
                    microphone: preferences.microphone,
                    system_audio: preferences.system_audio,
                    language: preferences.language,
                    last_dictation: None,
                },
            )
            .map_err(service_error)
    }

    fn start(&self, options: RecordingOptions) -> Result<String, ServiceError> {
        self.kernel
            .speech
            .start(
                &self.plugin,
                sources(&options),
                options.model.as_deref(),
                options.microphone.as_deref(),
                options.language.as_deref(),
            )
            .map_err(service_error)
    }

    fn read_recording(&self, id: &str) -> Result<Recording, ServiceError> {
        let snapshot = self
            .kernel
            .speech
            .read(&self.plugin, id)
            .map_err(service_error)?;
        Ok(Recording {
            id: snapshot.id,
            state: match snapshot.state {
                State::Recording => RecordingState::Recording,
                State::Finishing => RecordingState::Finishing,
                State::Finished => RecordingState::Finished,
                State::Failed => RecordingState::Failed,
                State::Cancelled => RecordingState::Cancelled,
            },
            elapsed_ms: snapshot.elapsed_ms,
            segments: snapshot.segments.iter().map(segment).collect(),
            pending: snapshot.pending.iter().map(segment).collect(),
            failure: snapshot.failure,
        })
    }

    fn stop(&self, id: &str) -> Result<(), ServiceError> {
        self.kernel
            .speech
            .stop(&self.plugin, id)
            .map_err(service_error)
    }

    fn cancel(&self, id: &str) -> Result<(), ServiceError> {
        self.kernel
            .speech
            .cancel(&self.plugin, id)
            .map_err(service_error)
    }

    /// Write the audio beside the object `object`, named after its file,
    /// as `Standup.wav` beside `Standup.md`, with a number when taken.
    fn save_audio(&self, id: &str, object: &str) -> Result<WorkspacePath, ServiceError> {
        let bytes = self
            .kernel
            .speech
            .wav(&self.plugin, id)
            .map_err(service_error)?;
        let engine = self.workspace.engine();
        let path = engine
            .read_object(object)
            .map_err(|_| ServiceError::NotFound(object.to_owned()))?
            .relative_path;
        let stem = path.strip_suffix(".md").unwrap_or(&path).to_owned();
        for number in 0..100 {
            let candidate = if number == 0 {
                format!("{stem}.wav")
            } else {
                format!("{stem} {number}.wav")
            };
            match engine.create_file(&candidate, &bytes) {
                Ok(()) => return WorkspacePath::new(&candidate),
                Err(error) if error.code == "path_exists" => continue,
                Err(error) => {
                    tracing::warn!(code = %error.code, "a recording's audio didn't save");
                    return Err(ServiceError::Failed(
                        "Noura couldn't save the audio in the workspace. Check the disk."
                            .to_owned(),
                    ));
                }
            }
        }
        Err(ServiceError::Failed(
            "Noura couldn't find a free name for the audio.".to_owned(),
        ))
    }

    fn keep_audio(&self, id: &str, days: u32) -> Result<(), ServiceError> {
        self.kernel
            .speech
            .keep_audio(&self.plugin, id, days)
            .map_err(service_error)
    }

    fn forget(&self, id: &str) -> Result<(), ServiceError> {
        self.kernel
            .speech
            .forget(&self.plugin, id)
            .map_err(service_error)
    }

    fn remember_dictation(&self, text: &str) -> Result<(), ServiceError> {
        self.kernel
            .speech
            .remember_dictation(&self.plugin, text)
            .map_err(service_error)
    }

    fn last_dictation(&self) -> Result<Option<String>, ServiceError> {
        Ok(self.kernel.speech.last_dictation(&self.plugin))
    }
}

impl RecordingSignalsService for Access {
    fn indicator_available(&self) -> Result<bool, ServiceError> {
        Ok(self.kernel.speech.indicator_available())
    }

    fn start(
        &self,
        options: RecordingOptions,
        signals: RecordingSignals,
    ) -> Result<String, ServiceError> {
        self.kernel
            .speech
            .start_with_signals(
                &self.plugin,
                sources(&options),
                options.model.as_deref(),
                options.microphone.as_deref(),
                options.language.as_deref(),
                choice(&signals),
            )
            .map_err(service_error)
    }

    fn hands_free(&self, id: &str) -> Result<(), ServiceError> {
        self.kernel
            .speech
            .hands_free(&self.plugin, id)
            .map_err(service_error)
    }

    fn set_next_waiting(&self, id: &str, waiting: bool) -> Result<(), ServiceError> {
        self.kernel
            .speech
            .set_next_waiting(&self.plugin, id, waiting)
            .map_err(service_error)
    }

    fn finish(&self, id: &str, outcome: RecordingOutcome) -> Result<(), ServiceError> {
        let outcome = match outcome {
            RecordingOutcome::Done => Outcome::Done,
            RecordingOutcome::NothingHeard => Outcome::NothingHeard,
            RecordingOutcome::NotPasted => Outcome::NotPasted,
        };
        self.kernel
            .speech
            .finish(&self.plugin, id, outcome)
            .map_err(service_error)
    }

    fn preview(&self, signals: RecordingSignals) -> Result<(), ServiceError> {
        if !self.navigator.answering_settings() {
            tracing::warn!(plugin = %self.plugin, "a plugin previewed outside its settings page");
            return Err(ServiceError::Failed(
                "Noura previews only when you act in Settings.".to_owned(),
            ));
        }
        self.kernel
            .speech
            .preview_signals(&self.plugin, choice(&signals))
            .map_err(service_error)
    }
}

impl ShortcutService for Access {
    fn shortcuts(&self) -> Result<Vec<ShortcutState>, ServiceError> {
        let registered = self.kernel.registered.lock();
        Ok(self
            .shortcuts
            .iter()
            .map(|shortcut| ShortcutState {
                id: shortcut.id.clone(),
                title: shortcut.title.clone(),
                keys: self.kernel.speech.shortcut_keys(
                    &self.plugin,
                    &shortcut.id,
                    shortcut.keys_here(),
                ),
                registered: registered
                    .get(&(self.plugin.clone(), shortcut.id.clone()))
                    .copied()
                    .unwrap_or(false),
            })
            .collect())
    }
}

impl PasteService for Access {
    fn paste(&self, text: &str, method: PasteMethod) -> Result<(), ServiceError> {
        if !self.navigator.answering() {
            tracing::warn!(plugin = %self.plugin, "a plugin pasted outside an event you caused");
            return Err(ServiceError::Failed(
                "Noura pastes only when you act.".to_owned(),
            ));
        }
        self.kernel
            .speech
            .paste(text, matches!(method, PasteMethod::Typing))
            .inspect_err(|error| {
                tracing::warn!(plugin = %self.plugin, code = %error.code, "a paste failed");
            })
            .map_err(service_error)
    }

    fn copy(&self, text: &str) -> Result<(), ServiceError> {
        self.kernel.speech.copy(text).map_err(service_error)
    }
}

impl MenuBarService for Access {
    fn set_entries(&self, entries: Vec<MenuBarEntry>) -> Result<(), ServiceError> {
        let mut menus = self.kernel.menus.lock();
        if entries.is_empty() {
            menus.remove(&self.plugin);
        } else {
            menus.insert(self.plugin.clone(), entries);
        }
        drop(menus);
        self.kernel.changed();
        Ok(())
    }
}

impl NotificationService for Access {
    fn notify(&self, notification: Notification) -> Result<(), ServiceError> {
        if !self.navigator.answering() {
            return Err(ServiceError::Failed(
                "Noura shows notifications only when you act.".to_owned(),
            ));
        }
        self.kernel.show(&self.plugin, notification)
    }

    fn notify_after(&self, notification: Notification, wait: Duration) -> Result<(), ServiceError> {
        if !self.navigator.answering() {
            return Err(ServiceError::Failed(
                "Noura shows notifications only when you act.".to_owned(),
            ));
        }
        // The system asks whether Noura may notify you now, while you know
        // why, not when the time comes.
        self.kernel.notifier.request_permission();
        let waiting = Waiting {
            notification,
            at: SystemTime::now() + wait,
        };
        self.kernel
            .waiting
            .lock()
            .insert(self.plugin.clone(), waiting);
        Ok(())
    }

    fn withdraw(&self, id: &str) -> Result<(), ServiceError> {
        let key = format!("{}/{id}", self.plugin);
        self.kernel
            .waiting
            .lock()
            .retain(|plugin, waiting| *plugin != self.plugin || waiting.notification.id != id);
        if let Some(keys) = self.kernel.notified.lock().get_mut(&self.plugin) {
            keys.retain(|known| *known != key);
        }
        self.kernel.notifier.withdraw(&key);
        Ok(())
    }
}

impl SpeechKernel {
    /// Show the notifications whose time came by `now`.
    fn show_due(&self, now: SystemTime) {
        // The lock stays while they show, so a plugin that stops
        // meanwhile takes away what just showed.
        let mut waiting = self.waiting.lock();
        let due: Vec<String> = waiting
            .iter()
            .filter(|(_, waiting)| waiting.at <= now)
            .map(|(plugin, _)| plugin.clone())
            .collect();
        for plugin in due {
            if let Some(waiting) = waiting.remove(&plugin) {
                let _ = self.show(&plugin, waiting.notification);
            }
        }
    }

    /// Show `notification` of the plugin `plugin`.
    fn show(&self, plugin: &str, notification: Notification) -> Result<(), ServiceError> {
        let key = format!("{plugin}/{}", notification.id);
        let weak = self.this.clone();
        let plugin = plugin.to_owned();
        let owner = plugin.clone();
        let id = notification.id.clone();
        let chosen: NotificationChosen = Arc::new(move |action| {
            let Some(kernel) = weak.upgrade() else {
                return;
            };
            let event = KernelEvent::NotificationChosen(NotificationChoice {
                id: id.clone(),
                action,
            });
            kernel.pending.lock().push((owner.clone(), Some(event)));
            kernel.wake();
        });
        let title = notification.title.clone();
        let body = notification.body.clone();
        self.notifier
            .show(
                SystemNotification {
                    key: key.clone(),
                    title: notification.title,
                    body: notification.body,
                    actions: notification
                        .actions
                        .into_iter()
                        .map(|action| (action.id, action.label))
                        .collect(),
                },
                chosen,
            )
            .map_err(|message| {
                tracing::warn!(%message, "a notification didn't show; showing in-app notice");
                self.fallback_notices
                    .lock()
                    .push(FallbackNotice { title, body });
                self.wake();
                ServiceError::Failed("Noura couldn't show the notification.".to_owned())
            })?;
        let mut notified = self.notified.lock();
        let keys = notified.entry(plugin).or_default();
        if !keys.contains(&key) {
            keys.push(key);
        }
        Ok(())
    }
}

/// Tray menu ordering: Transcription first (Record Meeting), then Dictation
/// (Paste Last, Speech Model), then any other plugins alphabetically.
fn tray_plugin_order(plugin: &str) -> (u8, &str) {
    match plugin {
        "transcription" => (0, plugin),
        "dictation" => (1, plugin),
        _ => (2, plugin),
    }
}

/// Whether an older Dictation plugin settings file on this device had
/// `sounds: false`, used once to carry that choice into `speech/state.json`.
fn legacy_dictation_sounds_disabled(app_data: &std::path::Path) -> bool {
    let path = app_data.join("plugin-settings/dictation.yaml");
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    let Ok(settings) = workspace_format::parse_plugin_settings(&bytes) else {
        return false;
    };
    let json = workspace_format::plugin_settings_to_json(&settings);
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&json) else {
        return false;
    };
    value.get("sounds").and_then(serde_json::Value::as_bool) == Some(false)
}

#[cfg(test)]
mod tests {
    use super::tray_plugin_order;

    #[test]
    fn tray_menu_orders_transcription_before_dictation_and_others() {
        let mut plugins = ["zebra", "dictation", "alpha", "transcription"];
        plugins.sort_by(|a, b| tray_plugin_order(a).cmp(&tray_plugin_order(b)));
        assert_eq!(plugins, ["transcription", "dictation", "alpha", "zebra"]);
    }
}

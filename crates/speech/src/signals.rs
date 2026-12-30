//! What shows and plays while a plugin records: the indicator above every
//! app, and the sounds that say the microphone is on, off, or that nothing
//! came of it.
//!
//! Both follow the recording itself. The indicator says Noura listens only
//! while the microphone's sound arrives and moves with that sound, so a
//! plugin can't make it claim anything. A plugin chooses where it shows
//! and whether sounds play, for its own recordings. A plugin's sounds come
//! a second apart, except that a recording's end may sound right after its
//! start, so a short one still says it stopped.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::engine::SAMPLE_RATE;
use crate::recording::{Observer, State};
use crate::{Result, SpeechError};

/// The least time between two sounds of one plugin, but for a recording's
/// end after its own start.
pub const SOUND_EVERY: Duration = Duration::from_secs(1);
/// How long the microphone stays open, unheard, after a recording that
/// ends over Bluetooth: closing it at once would cut the stop sound while
/// the headset changes modes.
pub const BLUETOOTH_HOLD: Duration = Duration::from_millis(250);
/// How long a message shows.
const MESSAGE: Duration = Duration::from_millis(1800);
/// How long one shows that asks for something.
const REQUEST: Duration = Duration::from_millis(3200);
/// How long the indicator waits to hear what became of the text.
const OUTCOME: Duration = Duration::from_secs(2);
const PREVIEW: Duration = Duration::from_secs(2);
/// Without sound for this long, the microphone isn't listening: it went
/// away, or the computer slept.
const SILENT_DEVICE: Duration = Duration::from_millis(500);
/// How long after a sound its end can still reach the microphone.
const SOUND_LINGERS: Duration = Duration::from_millis(250);

/// The edge of the screen the indicator shows at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    Top,
    Bottom,
}

/// What a plugin chose for one recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    /// Where the indicator shows, or `None` for no indicator.
    pub indicator: Option<Position>,
    pub sounds: bool,
}

/// What became of a finished recording's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Done,
    NothingHeard,
    NotPasted,
}

/// Why no text comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    NothingHeard,
    /// No speech model is downloaded yet, so no microphone opened.
    NoModel,
    NotRecorded,
    NotTranscribed,
    NotPasted,
}

/// Where the recording is, as the indicator shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    /// The microphone is opening, or stopped sending sound.
    Starting,
    /// `level` is how loud the voice is, from 0 to 1.
    Listening {
        level: f32,
    },
    Transcribing,
    Message(Message),
}

/// What the indicator shows now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sight {
    pub position: Position,
    pub phase: Phase,
    /// Seconds recorded, while the recording goes on with the keys up.
    pub hands_free: Option<u32>,
    /// Another recording waits for this one's text.
    pub next: bool,
    /// Nothing records: this shows a choice in Settings.
    pub preview: bool,
}

/// Reads what to show now, or `None` once nothing does.
pub type Sights = Arc<dyn Fn() -> Option<Sight> + Send + Sync>;

/// The window above every app.
pub trait Indicator: Send + Sync {
    /// Whether this desktop lets one show.
    fn available(&self) -> bool;

    /// Show what `sights` gives until it gives nothing. It returns at
    /// once, and a call while the indicator shows changes nothing.
    fn show(&self, sights: Sights);

    /// Tell a screen reader what became of a recording: its text went in
    /// with `None`, or why it didn't. Never called while anything records,
    /// since the microphone would hear it.
    fn announce(&self, message: Option<Message>);
}

/// An indicator for clients without one.
pub struct NoIndicator;

impl Indicator for NoIndicator {
    fn available(&self) -> bool {
        false
    }

    fn show(&self, _: Sights) {}

    fn announce(&self, _: Option<Message>) {}
}

/// Which character of Noura's sounds plays for a recording.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SoundVoice {
    #[default]
    Glass,
    Felt,
    Hum,
}

impl SoundVoice {
    pub const ALL: [Self; 3] = [Self::Glass, Self::Felt, Self::Hum];
}

/// The sound setting on this device: a voice, or silent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum DictationSound {
    #[default]
    Glass,
    Felt,
    Hum,
    Off,
}

impl DictationSound {
    pub const ALL: [Self; 4] = [Self::Glass, Self::Felt, Self::Hum, Self::Off];

    pub fn voice(self) -> Option<SoundVoice> {
        match self {
            Self::Glass => Some(SoundVoice::Glass),
            Self::Felt => Some(SoundVoice::Felt),
            Self::Hum => Some(SoundVoice::Hum),
            Self::Off => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Glass => "glass",
            Self::Felt => "felt",
            Self::Hum => "hum",
            Self::Off => "off",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "glass" => Some(Self::Glass),
            "felt" => Some(Self::Felt),
            "hum" => Some(Self::Hum),
            "off" => Some(Self::Off),
            _ => None,
        }
    }
}

impl Serialize for DictationSound {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for DictationSound {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct Visitor;

        impl serde::de::Visitor<'_> for Visitor {
            type Value = DictationSound;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a sound voice name or boolean")
            }

            fn visit_bool<E>(self, value: bool) -> std::result::Result<Self::Value, E> {
                Ok(if value {
                    DictationSound::Glass
                } else {
                    DictationSound::Off
                })
            }

            fn visit_str<E>(self, value: &str) -> std::result::Result<Self::Value, E> {
                Ok(DictationSound::from_name(value).unwrap_or_default())
            }
        }

        deserializer.deserialize_any(Visitor)
    }
}

/// Noura's own sounds. A plugin can't bring others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Start,
    Stop,
    Nothing,
}

/// The computer's output.
pub trait Player: Send + Sync {
    /// Play `sound` in `voice` on the default output. It returns at once.
    fn play(&self, voice: SoundVoice, sound: Sound);

    /// How long `sound` in `voice` is.
    fn length(&self, voice: SoundVoice, sound: Sound) -> Duration;

    /// Whether the last sound played on a Bluetooth device.
    fn over_bluetooth(&self) -> bool;
}

/// A player for clients without one.
pub struct NoPlayer;

impl Player for NoPlayer {
    fn play(&self, _: SoundVoice, _: Sound) {}

    fn length(&self, _: SoundVoice, _: Sound) -> Duration {
        Duration::ZERO
    }

    fn over_bluetooth(&self) -> bool {
        false
    }
}

/// How loud the voice is over the room, from each chunk's level.
#[derive(Debug, Default)]
struct Loudness {
    /// The room's own level and the voice's loudest lately, in dBFS.
    range: Option<(f32, f32)>,
}

impl Loudness {
    fn hear(&mut self, samples: &[f32]) -> f32 {
        let seconds = samples.len() as f32 / SAMPLE_RATE as f32;
        let power = samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32;
        let now = 10.0 * power.max(1e-9).log10();
        let (mut room, mut voice) = self.range.unwrap_or((now.min(-48.0), -30.0));
        // The room shows in the pauses, and creeps up when it gets louder.
        room = if now < room {
            room + (now - room) * (seconds / 0.12).min(1.0)
        } else {
            (room + 1.2 * seconds).min(now)
        };
        voice = if now > voice {
            voice + (now - voice) * (seconds / 0.1).min(1.0)
        } else {
            voice - 4.0 * seconds
        }
        .max(room + 17.0);
        self.range = Some((room, voice));
        let quiet = room + 7.0;
        ((now - quiet) / (voice - quiet)).clamp(0.0, 1.0)
    }
}

/// What a recording's sound says, read by the indicator as it draws.
struct Meter {
    began: Instant,
    loudness: Mutex<Loudness>,
    level: AtomicU32,
    /// Samples so far.
    samples: AtomicU64,
    /// Milliseconds after `began`, plus one, of the last sound. 0 is none.
    heard_at: AtomicU64,
    /// Milliseconds after `began` until which the microphone may hear
    /// Noura's own sound.
    own_until: AtomicU64,
    /// Whether the microphone sent something other than digital silence,
    /// which is all it sends until you allow it.
    began_hearing: AtomicBool,
}

impl Meter {
    fn new() -> Self {
        Self {
            began: Instant::now(),
            loudness: Mutex::default(),
            level: AtomicU32::new(0),
            samples: AtomicU64::new(0),
            heard_at: AtomicU64::new(0),
            own_until: AtomicU64::new(0),
            began_hearing: AtomicBool::new(false),
        }
    }

    fn now(&self) -> u64 {
        self.began.elapsed().as_millis() as u64
    }

    /// Take in `samples`. Returns whether they're the first real sound.
    fn hear(&self, samples: &[f32]) -> bool {
        self.samples
            .fetch_add(samples.len() as u64, Ordering::Relaxed);
        let first = !self.began_hearing.load(Ordering::Relaxed)
            && samples.iter().any(|sample| *sample != 0.0);
        if first {
            self.began_hearing.store(true, Ordering::Relaxed);
        }
        if self.began_hearing.load(Ordering::Relaxed) {
            let level = self.loudness.lock().hear(samples);
            self.level.store(level.to_bits(), Ordering::Relaxed);
            self.heard_at.store(self.now() + 1, Ordering::Relaxed);
        }
        first
    }

    fn phase(&self) -> Phase {
        let heard = self.heard_at.load(Ordering::Relaxed);
        if heard == 0 || self.now() + 1 > heard + SILENT_DEVICE.as_millis() as u64 {
            return Phase::Starting;
        }
        let level = f32::from_bits(self.level.load(Ordering::Relaxed));
        // Noura's own sound isn't your voice.
        Phase::Listening {
            level: if self.hears_us() {
                level.min(0.12)
            } else {
                level
            },
        }
    }

    fn hears_us(&self) -> bool {
        self.now() < self.own_until.load(Ordering::Relaxed)
    }

    fn seconds(&self) -> u32 {
        (self.samples.load(Ordering::Relaxed) / u64::from(SAMPLE_RATE)) as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    Opening,
    Recording,
    Transcribing,
    /// The text is in, and the plugin hasn't said what became of it.
    Finished,
    Message(Message),
    Preview,
}

impl Stage {
    fn live(self) -> bool {
        matches!(self, Self::Opening | Self::Recording | Self::Transcribing)
    }

    fn microphone(self) -> bool {
        matches!(self, Self::Opening | Self::Recording)
    }
}

struct Entry {
    plugin: String,
    /// The recording's ID, or empty for a preview.
    id: String,
    choice: Choice,
    voice: Option<SoundVoice>,
    stage: Stage,
    meter: Arc<Meter>,
    hands_free: bool,
    next: bool,
    until: Option<Instant>,
}

/// When the stop sound plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StopSound {
    /// It plays already, or once the start sound ends; close the microphone
    /// after this long.
    Playing(Duration),
    /// Close the microphone, then call [`Signals::stopped`].
    After,
    None,
}

/// One plugin's last sound.
#[derive(Default)]
struct Turn {
    /// The recording whose start sound was the last one that played.
    /// Nothing else gets to end sooner than [`SOUND_EVERY`].
    started: Option<String>,
    /// When it was to play.
    booked: Option<Instant>,
    /// When it did.
    played: Option<Instant>,
}

impl Turn {
    /// Whether `sound` ends the recording `id`, whose start was the last
    /// sound to play.
    fn ends(&self, id: &str, sound: Sound) -> bool {
        sound != Sound::Start && self.started.as_deref() == Some(id)
    }

    fn free_at(&self) -> Option<Instant> {
        self.booked.max(self.played).map(|last| last + SOUND_EVERY)
    }
}

/// The indicator and the sounds of every plugin's recordings.
pub struct Signals {
    indicator: Arc<dyn Indicator>,
    player: Arc<dyn Player>,
    entries: Mutex<Vec<Entry>>,
    /// When each plugin may sound. It outlives the plugin's recordings and
    /// restarts.
    turns: Mutex<BTreeMap<String, Turn>>,
    me: Weak<Self>,
}

impl Signals {
    pub(crate) fn new(indicator: Arc<dyn Indicator>, player: Arc<dyn Player>) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            indicator,
            player,
            entries: Mutex::new(Vec::new()),
            turns: Mutex::new(BTreeMap::new()),
            me: me.clone(),
        })
    }

    pub fn indicator_available(&self) -> bool {
        self.indicator.available()
    }

    /// What the indicator shows now: the newest recording, or else the
    /// newest message or preview.
    fn sight(&self) -> Option<Sight> {
        let mut entries = self.entries.lock();
        let now = Instant::now();
        entries.retain(|entry| entry.until.is_none_or(|until| now < until));
        let shown = || {
            entries
                .iter()
                .rev()
                .filter(|entry| entry.choice.indicator.is_some())
        };
        let entry = shown()
            .find(|entry| entry.stage.live())
            .or_else(|| shown().next())?;
        let phase = match entry.stage {
            Stage::Opening => Phase::Starting,
            Stage::Recording => entry.meter.phase(),
            Stage::Transcribing | Stage::Finished => Phase::Transcribing,
            Stage::Message(message) => Phase::Message(message),
            Stage::Preview => Phase::Listening {
                level: preview_level(entry.meter.began.elapsed()),
            },
        };
        Some(Sight {
            position: entry.choice.indicator?,
            phase,
            hands_free: (entry.hands_free && entry.stage.microphone())
                .then(|| entry.meter.seconds()),
            next: entry.next,
            preview: entry.stage == Stage::Preview,
        })
    }

    fn show(&self) {
        let me = self.me.clone();
        self.indicator
            .show(Arc::new(move || me.upgrade().and_then(|me| me.sight())));
    }

    /// `plugin` is about to record as `id`: the indicator shows before the
    /// microphone opens. Returns what hears the recording.
    pub(crate) fn begin(
        &self,
        plugin: &str,
        id: &str,
        choice: Choice,
        voice: Option<SoundVoice>,
    ) -> Arc<dyn Observer> {
        let meter = Arc::new(Meter::new());
        {
            let mut entries = self.entries.lock();
            // A preview gives way, and so does this plugin's last message.
            entries.retain(|entry| entry.stage.live() || entry.stage == Stage::Finished);
            entries.push(Entry {
                plugin: plugin.to_owned(),
                id: id.to_owned(),
                choice,
                voice: choice.sounds.then_some(voice).flatten(),
                stage: Stage::Opening,
                meter: meter.clone(),
                hands_free: false,
                next: false,
                until: None,
            });
        }
        if choice.indicator.is_some() {
            self.show();
        }
        Arc::new(Watch {
            signals: self.me.clone(),
            id: id.to_owned(),
            meter,
        })
    }

    /// The recording `id` runs.
    pub(crate) fn opened(&self, id: &str) {
        self.change(id, |entry| {
            if entry.stage == Stage::Opening {
                entry.stage = Stage::Recording;
            }
        });
        // Sound can arrive before the microphone's opening returns.
        self.start_sound(id);
    }

    /// The recording `id` couldn't start.
    pub(crate) fn refused(&self, id: &str, error: &SpeechError) {
        let message = if error.code == "model_missing" {
            Message::NoModel
        } else {
            Message::NotRecorded
        };
        self.fail(id, message);
    }

    fn change<R>(&self, id: &str, change: impl FnOnce(&mut Entry) -> R) -> Option<R> {
        self.entries
            .lock()
            .iter_mut()
            .find(|entry| entry.id == id && !id.is_empty())
            .map(change)
    }

    fn fail(&self, id: &str, message: Message) {
        let told = self.change(id, |entry| {
            entry.stage = Stage::Message(message);
            let long = if message == Message::NoModel {
                REQUEST
            } else {
                MESSAGE
            };
            entry.until = Some(Instant::now() + long);
            let next = std::mem::take(&mut entry.next);
            (!next).then(|| (entry.plugin.clone(), entry.choice, entry.voice))
        });
        if let Some(Some((plugin, choice, voice))) = told {
            self.tell(&plugin, id, choice, voice, Some(message));
        }
    }

    /// Say what became of a recording, by ear and to a screen reader.
    fn tell(
        &self,
        plugin: &str,
        id: &str,
        choice: Choice,
        voice: Option<SoundVoice>,
        message: Option<Message>,
    ) {
        if let Some(voice) = voice
            && message.is_some()
        {
            self.sound(plugin, id, voice, Sound::Nothing, |signals| {
                !signals.microphone_on()
            });
        }
        if choice.indicator.is_some() && !self.microphone_on() {
            self.indicator.announce(message);
        }
    }

    fn microphone_on(&self) -> bool {
        self.entries
            .lock()
            .iter()
            .any(|entry| entry.stage.microphone())
    }

    fn start_sound(&self, id: &str) {
        let due = self.change(id, |entry| {
            // Once: `own_until` stays 0 until the sound is on its way.
            let voice = entry.voice?;
            let due = entry.stage == Stage::Recording
                && entry.meter.began_hearing.load(Ordering::Relaxed)
                && entry.meter.own_until.load(Ordering::Relaxed) == 0;
            if due {
                entry.meter.own_until.store(1, Ordering::Relaxed);
            }
            due.then(|| (entry.plugin.clone(), voice))
        });
        if let Some(Some((plugin, voice))) = due {
            let own = id.to_owned();
            self.sound(&plugin, id, voice, Sound::Start, move |signals| {
                let ends = signals.player.length(voice, Sound::Start) + SOUND_LINGERS;
                signals
                    .change(&own, |entry| {
                        let on = entry.stage == Stage::Recording;
                        if on {
                            let until = entry.meter.now() + ends.as_millis() as u64;
                            entry.meter.own_until.store(until, Ordering::Relaxed);
                        }
                        on
                    })
                    .unwrap_or(false)
            });
        }
    }

    /// Play `sound` in `voice` of `plugin`'s recording `id` if `wanted`
    /// still says so once its turn comes: a second after its last one, or
    /// right after its own start sound. A stop sound any later would
    /// mislead, so it doesn't play. Returns how long it waits, or `None`
    /// when it won't play.
    fn sound(
        &self,
        plugin: &str,
        id: &str,
        voice: SoundVoice,
        sound: Sound,
        wanted: impl FnOnce(&Self) -> bool + Send + 'static,
    ) -> Option<Duration> {
        let now = Instant::now();
        let at = {
            let mut turns = self.turns.lock();
            let turn = turns.entry(plugin.to_owned()).or_default();
            let at = if turn.ends(id, sound) {
                let started = turn.played.unwrap_or(now);
                now.max(started + self.player.length(voice, Sound::Start))
            } else {
                let at = turn.free_at().map_or(now, |free| free.max(now));
                let late = at.duration_since(now);
                if late > SOUND_EVERY || (!late.is_zero() && sound == Sound::Stop) {
                    return None;
                }
                at
            };
            turn.booked = Some(at);
            at
        };
        if at <= now {
            self.play(plugin, id, voice, sound, wanted);
            return Some(Duration::ZERO);
        }
        let me = self.me.clone();
        let (plugin, id) = (plugin.to_owned(), id.to_owned());
        std::thread::Builder::new()
            .name("noura-sound-turn".into())
            .spawn(move || {
                std::thread::sleep(at.saturating_duration_since(Instant::now()));
                if let Some(me) = me.upgrade() {
                    me.play(&plugin, &id, voice, sound, wanted);
                }
            })
            .ok()
            .map(|_| at.duration_since(now))
    }

    /// Play `sound` in `voice` now, unless the plugin's last one played
    /// less than a second ago after all, as when its thread woke late.
    fn play(
        &self,
        plugin: &str,
        id: &str,
        voice: SoundVoice,
        sound: Sound,
        wanted: impl FnOnce(&Self) -> bool,
    ) {
        if !wanted(self) {
            return;
        }
        let mut turns = self.turns.lock();
        let turn = turns.entry(plugin.to_owned()).or_default();
        let now = Instant::now();
        if !turn.ends(id, sound)
            && turn
                .played
                .is_some_and(|played| now.duration_since(played) < SOUND_EVERY)
        {
            return;
        }
        turn.played = Some(now);
        turn.started = (sound == Sound::Start && !id.is_empty()).then(|| id.to_owned());
        self.player.play(voice, sound);
    }

    /// The recording `id` is about to stop.
    pub(crate) fn stopping(&self, id: &str) -> StopSound {
        let plugin = self.change(id, |entry| {
            // A recording that never heard anything made no start sound.
            let voice = entry.voice?;
            (entry.stage == Stage::Recording && entry.meter.began_hearing.load(Ordering::Relaxed))
                .then(|| (entry.plugin.clone(), voice))
        });
        let Some(Some((plugin, voice))) = plugin else {
            return StopSound::None;
        };
        if self.player.over_bluetooth() {
            self.stop_sound(&plugin, id, voice)
                .map_or(StopSound::None, |wait| {
                    StopSound::Playing(wait + BLUETOOTH_HOLD)
                })
        } else {
            StopSound::After
        }
    }

    /// The microphone of the recording `id` closed.
    pub(crate) fn stopped(&self, id: &str) {
        if let Some(Some((plugin, voice))) =
            self.change(id, |entry| entry.voice.map(|v| (entry.plugin.clone(), v)))
        {
            self.stop_sound(&plugin, id, voice);
        }
    }

    /// Play the stop sound of the recording `id`, unless another one
    /// started while the start sound ended.
    fn stop_sound(&self, plugin: &str, id: &str, voice: SoundVoice) -> Option<Duration> {
        let own = id.to_owned();
        self.sound(plugin, id, voice, Sound::Stop, move |signals| {
            !signals
                .entries
                .lock()
                .iter()
                .any(|entry| entry.id != own && entry.stage.microphone())
        })
    }

    fn moved(&self, id: &str, state: State) {
        match state {
            State::Recording => {}
            State::Finishing => {
                self.change(id, |entry| entry.stage = Stage::Transcribing);
            }
            State::Finished => {
                self.change(id, |entry| {
                    entry.stage = Stage::Finished;
                    entry.until = Some(Instant::now() + OUTCOME);
                });
            }
            State::Failed => {
                let recorded = self.change(id, |entry| entry.stage == Stage::Transcribing);
                self.fail(
                    id,
                    if recorded == Some(true) {
                        Message::NotTranscribed
                    } else {
                        Message::NotRecorded
                    },
                );
            }
            State::Cancelled => self.entries.lock().retain(|entry| entry.id != id),
        }
    }

    /// Run `change` on `plugin`'s recording `id` when it has signals.
    fn owned<R>(
        &self,
        plugin: &str,
        id: &str,
        change: impl FnOnce(&mut Entry) -> Result<R>,
    ) -> Result<R> {
        self.entries
            .lock()
            .iter_mut()
            .find(|entry| entry.plugin == plugin && entry.id == id && !id.is_empty())
            .map_or_else(|| Err(SpeechError::not_found(id)), change)
    }

    /// `plugin`'s recording `id` goes on with the keys up.
    pub fn hands_free(&self, plugin: &str, id: &str) -> Result<()> {
        self.owned(plugin, id, |entry| {
            if !entry.stage.microphone() {
                return Err(SpeechError::failed(
                    "not_recording",
                    "The recording has stopped.",
                ));
            }
            entry.hands_free = true;
            Ok(())
        })
    }

    /// Whether another recording waits for the text of `plugin`'s `id`.
    pub fn set_next_waiting(&self, plugin: &str, id: &str, waiting: bool) -> Result<()> {
        self.owned(plugin, id, |entry| {
            entry.next = waiting;
            Ok(())
        })
    }

    /// Say what became of the text of `plugin`'s finished recording `id`.
    pub fn finish(&self, plugin: &str, id: &str, outcome: Outcome) -> Result<()> {
        let message = match outcome {
            Outcome::Done => None,
            Outcome::NothingHeard => Some(Message::NothingHeard),
            Outcome::NotPasted => Some(Message::NotPasted),
        };
        let choice = self.owned(plugin, id, |entry| {
            if entry.stage != Stage::Finished {
                return Err(SpeechError::failed(
                    "not_finished",
                    "The recording hasn't finished, or you already said how it ended.",
                ));
            }
            let now = Instant::now();
            match message {
                Some(message) => {
                    entry.stage = Stage::Message(message);
                    entry.until = Some(now + MESSAGE);
                }
                None => entry.until = Some(now),
            }
            let next = std::mem::take(&mut entry.next);
            Ok((!next).then_some((entry.choice, entry.voice)))
        })?;
        // The next recording's microphone would hear it.
        if let Some((choice, voice)) = choice {
            self.tell(plugin, id, choice, voice, message);
        }
        Ok(())
    }

    /// The recording `id` is forgotten. A message about it stays its time.
    pub(crate) fn forget(&self, id: &str) {
        self.entries
            .lock()
            .retain(|entry| entry.id != id || matches!(entry.stage, Stage::Message(_)));
    }

    /// Everything of `plugin` goes, as when you turn it off.
    pub(crate) fn forget_plugin(&self, plugin: &str) {
        self.entries.lock().retain(|entry| entry.plugin != plugin);
    }

    /// Play a short preview of `voice`'s start sound while no microphone
    /// listens.
    pub(crate) fn preview_sound(&self, voice: SoundVoice) {
        if !self.microphone_on() {
            self.player.play(voice, Sound::Start);
        }
    }

    /// Show and play `choice` for two seconds without a recording. The
    /// caller checks that you asked for it.
    pub(crate) fn preview(
        &self,
        plugin: &str,
        choice: Choice,
        voice: Option<SoundVoice>,
    ) -> Result<()> {
        let voice = choice.sounds.then_some(voice).flatten();
        {
            let mut entries = self.entries.lock();
            if entries.iter().any(|entry| entry.stage.live()) {
                return Err(SpeechError::failed("recording", "Noura is recording."));
            }
            entries.retain(|entry| entry.stage != Stage::Preview);
            entries.push(Entry {
                plugin: plugin.to_owned(),
                id: String::new(),
                choice,
                voice,
                stage: Stage::Preview,
                meter: Arc::new(Meter::new()),
                hands_free: false,
                next: false,
                until: Some(Instant::now() + PREVIEW),
            });
        }
        if choice.indicator.is_some() {
            self.show();
        }
        if let Some(voice) = voice {
            self.sound(plugin, "", voice, Sound::Start, |signals| {
                !signals.microphone_on()
            });
            let me = self.me.clone();
            let plugin = plugin.to_owned();
            // The stop sound a moment later, as after a short dictation.
            let _ = std::thread::Builder::new()
                .name("noura-sound-preview".into())
                .spawn(move || {
                    std::thread::sleep(SOUND_EVERY + Duration::from_millis(20));
                    if let Some(me) = me.upgrade()
                        && !me.microphone_on()
                    {
                        me.sound(&plugin, "", voice, Sound::Stop, |_| true);
                    }
                });
        }
        Ok(())
    }
}

/// A voice that says two short words.
fn preview_level(at: Duration) -> f32 {
    let at = at.as_secs_f32();
    let word = |middle: f32, wide: f32| (1.0 - ((at - middle) / wide).powi(2)).max(0.0);
    let voice = 0.8 * word(0.65, 0.38) + 0.65 * word(1.35, 0.32);
    voice * (0.72 + 0.28 * (at * 23.0).sin())
}

/// Hears one recording for [`Signals`].
struct Watch {
    signals: Weak<Signals>,
    id: String,
    meter: Arc<Meter>,
}

impl Observer for Watch {
    fn audio(&self, samples: &[f32]) -> bool {
        let first = self.meter.hear(samples);
        if first && let Some(signals) = self.signals.upgrade() {
            signals.start_sound(&self.id);
        }
        self.meter.hears_us()
    }

    fn moved(&self, state: State) {
        if let Some(signals) = self.signals.upgrade() {
            signals.moved(&self.id, state);
        }
    }
}

#[cfg(test)]
mod tests;

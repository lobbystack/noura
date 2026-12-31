//! The indicator's and the sounds' limits, driven as a plugin would and as
//! one that means harm would, with a fake microphone and with the real
//! recorder.

use std::path::Path;

use super::*;
use crate::audio::{AudioBackend, FakeAudio, FakeBackend, Source};
use crate::catalog::{ONBOARDING_MODEL, catalog};
use crate::engine::FakeEngine;
use crate::paste::Paster;
use crate::{Speech, SpeechConfig};

/// Chunks of 30 ms with the peak level `db`.
fn chunk(db: f32) -> Vec<f32> {
    let peak = 10f32.powf(db / 20.0) * 2f32.sqrt();
    (0..480).map(|n| (n as f32 * 0.3).sin() * peak).collect()
}

#[test]
fn the_level_rests_in_silence_and_moves_with_quiet_and_loud_voices() {
    for (room, voice) in [(-62.0, -24.0), (-70.0, -52.0), (-45.0, -18.0)] {
        let mut loudness = Loudness::default();
        let mut at = 0.0;
        for _ in 0..60 {
            at = loudness.hear(&chunk(room));
        }
        assert!(at < 0.05, "a room at {room}: {at}");
        for _ in 0..8 {
            at = loudness.hear(&chunk(voice));
        }
        assert!(at > 0.35, "a voice at {voice}: {at}");
        for _ in 0..20 {
            at = loudness.hear(&chunk(room));
        }
        assert!(at < 0.05, "the room again: {at}");
    }
}

#[test]
fn digital_silence_is_no_sound() {
    let meter = Meter::new();
    assert!(!meter.hear(&[0.0; 480]));
    assert_eq!(meter.phase(), Phase::Starting);
    assert!(meter.hear(&chunk(-60.0)));
    assert!(matches!(meter.phase(), Phase::Listening { .. }));
    assert!(!meter.hear(&chunk(-60.0)), "only once");
}

struct NoPaste;

impl Paster for NoPaste {
    fn paste(&self, _: &str, _: bool) -> Result<()> {
        Ok(())
    }

    fn copy(&self, _: &str) -> Result<()> {
        Ok(())
    }
}

/// Writes down what plays and shows.
#[derive(Default)]
struct Stage {
    played: Mutex<Vec<(SoundVoice, Sound, Instant)>>,
    said: Mutex<Vec<Option<Message>>>,
    sights: Mutex<Option<Sights>>,
    shows: AtomicU32,
    bluetooth: AtomicBool,
    /// How many captures were open as each sound played.
    open: Mutex<Vec<usize>>,
    audio: Mutex<Option<Arc<FakeAudio>>>,
}

impl Player for Stage {
    fn play(&self, voice: SoundVoice, sound: Sound) {
        self.played.lock().push((voice, sound, Instant::now()));
        if let Some(audio) = self.audio.lock().as_ref() {
            self.open.lock().push(audio.open_count());
        }
    }

    fn length(&self, _: SoundVoice, _: Sound) -> Duration {
        Duration::from_millis(300)
    }

    fn over_bluetooth(&self) -> bool {
        self.bluetooth.load(Ordering::SeqCst)
    }
}

impl Indicator for Stage {
    fn available(&self) -> bool {
        true
    }

    fn show(&self, sights: Sights) {
        *self.sights.lock() = Some(sights);
        self.shows.fetch_add(1, Ordering::SeqCst);
    }

    fn announce(&self, message: Option<Message>) {
        self.said.lock().push(message);
    }
}

impl Stage {
    fn sounds(&self) -> Vec<Sound> {
        self.played
            .lock()
            .iter()
            .map(|(_, sound, _)| *sound)
            .collect()
    }

    fn played_voices(&self) -> Vec<(SoundVoice, Sound)> {
        self.played
            .lock()
            .iter()
            .map(|(voice, sound, _)| (*voice, *sound))
            .collect()
    }

    fn sight(&self) -> Option<Sight> {
        let sights = self.sights.lock().clone();
        sights.and_then(|sights| sights())
    }

    fn phase(&self) -> Option<Phase> {
        self.sight().map(|sight| sight.phase)
    }
}

struct Kit {
    _folder: tempfile::TempDir,
    audio: Arc<FakeAudio>,
    stage: Arc<Stage>,
    speech: Arc<Speech>,
    /// The states each recording got to, once the signals knew.
    states: Arc<Mutex<Vec<(String, State)>>>,
}

/// Wait until `done`, for what another thread does.
fn until(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting until {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn open_with(
    engine: FakeEngine,
    audio: Arc<dyn AudioBackend>,
    stage: &Arc<Stage>,
) -> (tempfile::TempDir, Arc<Speech>) {
    let folder = tempfile::tempdir().unwrap();
    let speech = Speech::open(SpeechConfig {
        folder: folder.path().to_owned(),
        engine: Arc::new(engine),
        audio,
        paster: Arc::new(NoPaste),
        indicator: stage.clone(),
        player: stage.clone(),
        catalog: catalog(),
        languages: Arc::new(|| vec!["en".to_owned()]),
        #[cfg(feature = "download")]
        download: crate::download::DownloadOptions::default(),
        microphone_watch: None,
    });
    (folder, speech)
}

fn downloaded(folder: &Path) {
    let model = catalog().model(ONBOARDING_MODEL).unwrap();
    let path = folder.join("models").join(&model.file.filename);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"GGUF").unwrap();
}

fn kit_with(engine: FakeEngine) -> Kit {
    let audio = FakeAudio::new();
    let stage = Arc::new(Stage::default());
    *stage.audio.lock() = Some(audio.clone());
    let (folder, speech) = open_with(engine, Arc::new(FakeBackend(audio.clone())), &stage);
    downloaded(folder.path());
    let states = Arc::new(Mutex::new(Vec::new()));
    let (heard, weak) = (states.clone(), Arc::downgrade(&speech));
    speech.subscribe(move |event| {
        if let crate::Event::Recording { plugin, id, .. } = event
            && let Some(speech) = weak.upgrade()
            && let Ok(snapshot) = speech.read(&plugin, &id)
        {
            heard.lock().push((id, snapshot.state));
        }
    });
    Kit {
        _folder: folder,
        audio,
        stage,
        speech,
        states,
    }
}

fn kit() -> Kit {
    kit_with(FakeEngine::default())
}

const BOTH: Choice = Choice {
    indicator: Some(Position::Top),
    sounds: true,
};

impl Kit {
    fn start(&self, plugin: &str) -> Result<String> {
        self.start_as(plugin, BOTH)
    }

    fn start_as(&self, plugin: &str, choice: Choice) -> Result<String> {
        self.speech
            .start_with_signals(plugin, vec![Source::Microphone], None, None, None, choice)
    }

    fn speak(&self, ms: u64) {
        for _ in 0..ms.div_ceil(30) {
            self.audio.feed(Source::Microphone, &chunk(-20.0));
        }
    }

    /// Wait until the recording `id` is `state` and the signals know, as
    /// they do before a plugin hears of it.
    fn wait(&self, id: &str, state: State) {
        until(&format!("it is {state:?}"), || {
            let states = self.states.lock();
            states.iter().any(|heard| heard.0 == id && heard.1 == state)
        });
    }
}

#[test]
fn a_dictation_shows_and_sounds_from_the_key_to_the_text() {
    let kit = kit();
    let id = kit.start("dictation").unwrap();
    assert_eq!(kit.stage.phase(), Some(Phase::Starting));
    assert!(kit.stage.sounds().is_empty(), "nothing heard yet");
    // macOS sends silence while it asks for permission.
    kit.audio.feed(Source::Microphone, &[0.0; 480]);
    assert_eq!(kit.stage.phase(), Some(Phase::Starting));
    assert!(kit.stage.sounds().is_empty());
    kit.speak(90);
    assert!(matches!(kit.stage.phase(), Some(Phase::Listening { .. })));
    assert_eq!(kit.stage.sounds(), [Sound::Start]);
    assert_eq!(kit.stage.sight().unwrap().hands_free, None);
    std::thread::sleep(SOUND_EVERY);
    kit.speech.hands_free("dictation", &id).unwrap();
    kit.speak(1_200);
    assert_eq!(kit.stage.sight().unwrap().hands_free, Some(1));
    kit.speech.stop("dictation", &id).unwrap();
    assert_eq!(kit.stage.sounds(), [Sound::Start, Sound::Stop]);
    assert_eq!(*kit.stage.open.lock(), [1, 0], "it closed before the sound");
    kit.wait(&id, State::Finished);
    assert_eq!(kit.stage.phase(), Some(Phase::Transcribing));
    kit.speech.finish("dictation", &id, Outcome::Done).unwrap();
    assert_eq!(kit.stage.phase(), None, "it leaves at once");
    assert_eq!(*kit.stage.said.lock(), [None]);
    kit.speech.forget("dictation", &id).unwrap();
    assert_eq!(kit.stage.shows.load(Ordering::SeqCst), 1);
}

#[test]
fn a_recording_started_without_signals_shows_and_plays_nothing() {
    let kit = kit();
    let id = kit
        .speech
        .start("transcription", vec![Source::Microphone], None, None, None)
        .unwrap();
    kit.speak(300);
    assert!(kit.speech.hands_free("transcription", &id).is_err());
    kit.speech.stop("transcription", &id).unwrap();
    assert!(kit.stage.sounds().is_empty());
    assert_eq!(kit.stage.shows.load(Ordering::SeqCst), 0);
}

#[test]
fn each_choice_stands_alone() {
    let kit = kit();
    let quiet = Choice {
        indicator: Some(Position::Bottom),
        sounds: false,
    };
    let id = kit.start_as("dictation", quiet).unwrap();
    kit.speak(60);
    assert_eq!(kit.stage.sight().unwrap().position, Position::Bottom);
    kit.speech.cancel("dictation", &id).unwrap();
    assert!(kit.stage.sounds().is_empty());
    let unseen = Choice {
        indicator: None,
        sounds: true,
    };
    kit.start_as("dictation", unseen).unwrap();
    kit.speak(60);
    assert_eq!(kit.stage.sight(), None);
    assert_eq!(kit.stage.sounds(), [Sound::Start]);
    assert_eq!(kit.stage.shows.load(Ordering::SeqCst), 1);
}

#[test]
fn a_recording_of_system_audio_makes_no_sound() {
    let kit = kit();
    let id = kit
        .speech
        .start_with_signals(
            "dictation",
            vec![Source::Microphone, Source::SystemAudio],
            None,
            None,
            None,
            BOTH,
        )
        .unwrap();
    kit.speak(60);
    kit.speech.stop("dictation", &id).unwrap();
    assert!(kit.stage.sounds().is_empty());
}

#[test]
fn a_plugin_reaches_no_recording_but_its_own() {
    let kit = kit();
    let id = kit.start("dictation").unwrap();
    kit.speak(60);
    let before = kit.stage.sight();
    for other in ["evil", "", "Dictation"] {
        assert!(kit.speech.hands_free(other, &id).is_err());
        assert!(kit.speech.set_next_waiting(other, &id, true).is_err());
        assert!(kit.speech.finish(other, &id, Outcome::NotPasted).is_err());
        kit.speech.forget_plugin(other);
    }
    let now = kit.stage.sight();
    assert_eq!(
        now.map(|s| (s.hands_free, s.next)),
        before.map(|s| (s.hands_free, s.next))
    );
    assert!(kit.stage.said.lock().is_empty());
}

#[test]
fn nothing_signals_without_a_recording() {
    let kit = kit();
    for id in ["", "recording_1", "recording_99", "../x"] {
        assert!(kit.speech.hands_free("evil", id).is_err());
        assert!(kit.speech.set_next_waiting("evil", id, true).is_err());
        assert!(
            kit.speech
                .finish("evil", id, Outcome::NothingHeard)
                .is_err()
        );
    }
    // A preview has no ID to reach it by.
    kit.speech.preview_signals("evil", BOTH).unwrap();
    assert!(
        kit.speech
            .finish("evil", "", Outcome::NothingHeard)
            .is_err()
    );
    assert!(kit.speech.hands_free("evil", "").is_err());
    let before = kit.stage.sounds().len();
    assert!(before <= 1);
    assert_eq!(kit.stage.shows.load(Ordering::SeqCst), 1, "the preview's");
}

#[test]
fn an_outcome_comes_once_and_only_after_the_recording() {
    let kit = kit();
    let id = kit.start("dictation").unwrap();
    kit.speak(300);
    assert!(kit.speech.finish("dictation", &id, Outcome::Done).is_err());
    assert!(matches!(kit.stage.phase(), Some(Phase::Listening { .. })));
    kit.speech.stop("dictation", &id).unwrap();
    kit.wait(&id, State::Finished);
    kit.speech
        .finish("dictation", &id, Outcome::NothingHeard)
        .unwrap();
    for _ in 0..50 {
        assert!(
            kit.speech
                .finish("dictation", &id, Outcome::NotPasted)
                .is_err()
        );
    }
    assert_eq!(
        kit.stage.phase(),
        Some(Phase::Message(Message::NothingHeard))
    );
    assert_eq!(*kit.stage.said.lock(), [Some(Message::NothingHeard)]);
    // The message outlives the recording, and leaves by itself.
    kit.speech.forget("dictation", &id).unwrap();
    assert!(kit.stage.phase().is_some());
    std::thread::sleep(MESSAGE + Duration::from_millis(100));
    assert_eq!(kit.stage.phase(), None);
}

#[test]
fn one_plugin_never_sounds_more_than_once_a_second_but_to_end_a_recording() {
    let kit = kit();
    let began = Instant::now();
    // It starts, stops, cancels and forgets as fast as it can.
    let mut round = 0;
    while began.elapsed() < Duration::from_millis(3_300) {
        if let Ok(id) = kit.start("evil") {
            kit.speak(30);
            if round % 2 == 0 {
                let _ = kit.speech.stop("evil", &id);
            }
            let _ = kit.speech.forget("evil", &id);
            if round % 3 == 0 {
                kit.speech.forget_plugin("evil");
            }
        }
        let _ = kit.speech.preview_signals("evil", BOTH);
        round += 1;
    }
    std::thread::sleep(SOUND_EVERY * 2);
    let played = kit.stage.played.lock().clone();
    assert!(round > 20, "only {round} rounds");
    assert!(played.len() <= 10, "{played:?}");
    for pair in played.windows(2) {
        let apart = pair[1].2.duration_since(pair[0].2);
        // Only a recording's end comes sooner, and only after a start.
        let ends = pair[0].1 == Sound::Start && pair[1].1 != Sound::Start;
        assert!(ends || apart >= SOUND_EVERY, "{apart:?} in {played:?}");
    }
}

#[test]
fn a_short_dictation_sounds_when_it_stops() {
    let kit = kit();
    let id = kit.start("dictation").unwrap();
    kit.speak(300);
    kit.speech.stop("dictation", &id).unwrap();
    // It waits for the start sound to end, not for a second.
    until("it sounds", || kit.stage.sounds().len() > 1);
    assert_eq!(kit.stage.sounds(), [Sound::Start, Sound::Stop]);
    let played = kit.stage.played.lock().clone();
    let apart = played[1].2.duration_since(played[0].2);
    assert!(
        apart >= kit.stage.length(SoundVoice::Glass, Sound::Start),
        "{apart:?}"
    );
    assert!(apart < SOUND_EVERY, "{apart:?}");

    // The next recording's sounds keep their distance from this one's.
    kit.wait(&id, State::Finished);
    kit.speech.finish("dictation", &id, Outcome::Done).unwrap();
    let id = kit.start("dictation").unwrap();
    kit.speak(30);
    kit.speech.stop("dictation", &id).unwrap();
    std::thread::sleep(SOUND_EVERY + Duration::from_millis(300));
    assert_eq!(kit.stage.sounds().len(), 2, "too soon to start or stop");
}

#[test]
fn a_recording_that_fails_right_after_its_start_sounds_at_once() {
    let kit = kit();
    kit.start("dictation").unwrap();
    kit.speak(30);
    kit.audio.fail(Source::Microphone);
    until("it sounds", || kit.stage.sounds().len() > 1);
    assert_eq!(kit.stage.sounds(), [Sound::Start, Sound::Nothing]);
}

#[test]
fn a_recording_ends_early_only_after_its_own_start() {
    let kit = kit();
    let first = kit.start("evil").unwrap();
    kit.speak(30);
    std::thread::sleep(SOUND_EVERY + Duration::from_millis(50));
    let second = kit.start("evil").unwrap();
    kit.speak(30);
    assert_eq!(kit.stage.sounds(), [Sound::Start, Sound::Start]);
    kit.speech.stop("evil", &first).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(kit.stage.sounds().len(), 2, "the second one started since");
    kit.speech.stop("evil", &second).unwrap();
    assert_eq!(
        kit.stage.sounds(),
        [Sound::Start, Sound::Start, Sound::Stop]
    );
}

#[test]
fn a_preview_never_shows_or_sounds_over_a_recording() {
    let kit = kit();
    let id = kit.start("dictation").unwrap();
    kit.speak(60);
    assert!(kit.speech.preview_signals("evil", BOTH).is_err());
    assert!(!kit.stage.sight().unwrap().preview);
    kit.speech.cancel("dictation", &id).unwrap();
    // A recording without signals counts too.
    let id = kit
        .speech
        .start("transcription", vec![Source::Microphone], None, None, None)
        .unwrap();
    assert!(kit.speech.preview_signals("evil", BOTH).is_err());
    kit.speech.cancel("transcription", &id).unwrap();

    kit.speech.preview_signals("settings", BOTH).unwrap();
    assert!(kit.stage.sight().unwrap().preview);
    // A recording takes its place at once.
    kit.start("dictation").unwrap();
    assert_eq!(kit.stage.phase(), Some(Phase::Starting));
    assert!(!kit.stage.sight().unwrap().preview);
}

#[test]
fn a_preview_plays_both_sounds_and_ends() {
    let kit = kit();
    kit.speech.preview_signals("dictation", BOTH).unwrap();
    assert!(matches!(kit.stage.phase(), Some(Phase::Listening { .. })));
    std::thread::sleep(PREVIEW + Duration::from_millis(100));
    until("it sounds", || kit.stage.sounds().len() > 1);
    assert_eq!(kit.stage.sounds(), [Sound::Start, Sound::Stop]);
    assert_eq!(kit.stage.sight(), None);
    assert_eq!(kit.audio.open_count(), 0, "it opens no microphone");
}

#[test]
fn a_very_quick_press_leaves_nothing_behind() {
    let kit = kit();
    // Let go before any sound arrived: it never said it listened.
    let id = kit.start("dictation").unwrap();
    kit.speech.stop("dictation", &id).unwrap();
    kit.wait(&id, State::Finished);
    assert!(kit.stage.sounds().is_empty());
    kit.speech
        .finish("dictation", &id, Outcome::NothingHeard)
        .unwrap();
    assert_eq!(kit.stage.sounds(), [Sound::Nothing]);
    assert_eq!(kit.audio.open_count(), 0);
}

#[test]
fn cancelling_is_silent() {
    let kit = kit();
    let id = kit.start("dictation").unwrap();
    kit.speak(60);
    kit.speech.cancel("dictation", &id).unwrap();
    std::thread::sleep(SOUND_EVERY + Duration::from_millis(50));
    assert_eq!(kit.stage.sounds(), [Sound::Start]);
    assert_eq!(kit.stage.phase(), None);
    assert!(kit.stage.said.lock().is_empty());
}

#[test]
fn a_recording_that_cant_start_says_so() {
    // No model yet.
    let stage = Arc::new(Stage::default());
    let audio = FakeAudio::new();
    let (folder, speech) = open_with(
        FakeEngine::default(),
        Arc::new(FakeBackend(audio.clone())),
        &stage,
    );
    let start = |choice| {
        speech.start_with_signals(
            "dictation",
            vec![Source::Microphone],
            None,
            None,
            None,
            choice,
        )
    };
    // The microphone would refuse too, and nothing gets as far as asking.
    audio.broken.lock().push(Source::Microphone);
    assert!(start(BOTH).is_err());
    assert_eq!(stage.phase(), Some(Phase::Message(Message::NoModel)));
    assert_eq!(stage.sounds(), [Sound::Nothing], "no start sound");
    assert_eq!(*stage.said.lock(), [Some(Message::NoModel)]);
    // It leaves by itself.
    std::thread::sleep(REQUEST + Duration::from_millis(100));
    assert_eq!(stage.phase(), None);
    // With the indicator off, nothing shows or is read out.
    let off = Choice {
        indicator: None,
        sounds: false,
    };
    assert!(start(off).is_err());
    assert_eq!(stage.phase(), None);
    assert_eq!(stage.shows.load(Ordering::SeqCst), 1);
    assert_eq!(stage.said.lock().len(), 1);
    // A microphone that refuses, as without permission.
    downloaded(folder.path());
    assert!(start(BOTH).is_err());
    assert_eq!(stage.phase(), Some(Phase::Message(Message::NotRecorded)));
    assert_eq!(stage.said.lock().len(), 2);
}

#[test]
fn a_microphone_that_goes_away_stops_the_claim_to_listen() {
    let kit = kit();
    let id = kit.start("dictation").unwrap();
    kit.speak(90);
    assert!(matches!(kit.stage.phase(), Some(Phase::Listening { .. })));
    // The recorder opens the default device again for a few seconds, or
    // the computer slept.
    std::thread::sleep(SILENT_DEVICE + Duration::from_millis(50));
    assert_eq!(kit.stage.phase(), Some(Phase::Starting));
    kit.speak(30);
    assert!(matches!(kit.stage.phase(), Some(Phase::Listening { .. })));
    // It never came back.
    kit.audio.fail(Source::Microphone);
    assert_eq!(
        kit.stage.phase(),
        Some(Phase::Message(Message::NotRecorded))
    );
    kit.wait(&id, State::Failed);
}

#[test]
fn a_transcription_that_fails_says_so() {
    let kit = kit_with(FakeEngine {
        failing: true,
        ..FakeEngine::default()
    });
    let id = kit.start("dictation").unwrap();
    kit.speak(1_500);
    kit.speech.stop("dictation", &id).unwrap();
    kit.wait(&id, State::Failed);
    assert_eq!(
        kit.stage.phase(),
        Some(Phase::Message(Message::NotTranscribed))
    );
}

#[test]
fn the_newest_recording_shows_and_the_next_one_waits_quietly() {
    let kit = kit();
    let first = kit.start("dictation").unwrap();
    kit.speak(300);
    kit.speech.stop("dictation", &first).unwrap();
    kit.wait(&first, State::Finished);
    kit.speech
        .set_next_waiting("dictation", &first, true)
        .unwrap();
    assert!(kit.stage.sight().unwrap().next);
    let before = kit.stage.sounds().len();
    // The next recording's microphone would hear an outcome.
    kit.speech
        .finish("dictation", &first, Outcome::NothingHeard)
        .unwrap();
    assert_eq!(kit.stage.sounds().len(), before);
    assert!(kit.stage.said.lock().is_empty());
    kit.start("dictation").unwrap();
    assert_eq!(kit.stage.phase(), Some(Phase::Starting));
}

#[test]
fn over_bluetooth_the_microphone_closes_a_quarter_second_after_the_sound() {
    let kit = kit();
    kit.stage.bluetooth.store(true, Ordering::SeqCst);
    let id = kit.start("dictation").unwrap();
    kit.speak(600);
    std::thread::sleep(SOUND_EVERY);
    let kept = kit.speech.read("dictation", &id).unwrap().elapsed_ms;
    let stopped = Instant::now();
    kit.speech.stop("dictation", &id).unwrap();
    assert_eq!(*kit.stage.open.lock(), [1, 1], "it plays while it's open");
    // One chunk was on its way. What comes after it is nobody's.
    kit.speak(210);
    kit.wait(&id, State::Finished);
    let snapshot = kit.speech.read("dictation", &id).unwrap();
    assert!(snapshot.elapsed_ms <= kept + 30, "{}", snapshot.elapsed_ms);
    until("the microphone closes", || kit.audio.open_count() == 0);
    assert!(stopped.elapsed() >= BLUETOOTH_HOLD, "it closed too soon");
}

#[test]
fn turning_the_plugin_off_or_closing_noura_ends_what_shows() {
    let kit = kit();
    kit.start("dictation").unwrap();
    kit.speak(60);
    kit.speech.forget_plugin("dictation");
    assert_eq!(kit.stage.sight(), None);
    assert_eq!(kit.audio.open_count(), 0);
    kit.start("dictation").unwrap();
    // The recording goes on, so only closing Noura ends what shows. A
    // thread at work may hold the service a moment longer.
    assert_eq!(kit.stage.phase(), Some(Phase::Starting));
    let stage = kit.stage.clone();
    drop(kit);
    until("nothing shows", || stage.sight().is_none());
}

/// The start sound, as loud as speakers near the microphone make it.
fn leaked(sound: &[u8], gain: f32) -> Vec<f32> {
    let clip = crate::sounds::samples_at(sound, SAMPLE_RATE);
    clip.iter().map(|sample| sample * gain).collect()
}

#[test]
fn nouras_own_sound_isnt_taken_for_speech_the_detector_missed() {
    for voice in SoundVoice::ALL {
        let texts = |after: f32| {
            let engine = FakeEngine::default();
            let heard = engine.heard.clone();
            let kit = kit_with(engine);
            let id = kit.start("dictation").unwrap();
            // The room, then the start sound through the speakers, quiet
            // enough that the detector calls none of it speech.
            kit.audio.feed(Source::Microphone, &[0.000_2; 480]);
            for piece in leaked(crate::sounds::start_bytes(voice), 0.05).chunks(480) {
                kit.audio.feed(Source::Microphone, piece);
            }
            std::thread::sleep(Duration::from_millis(600));
            let murmur: Vec<f32> = (0..4_800).map(|n| (n as f32 * 0.3).sin() * after).collect();
            for piece in murmur.chunks(480) {
                kit.audio.feed(Source::Microphone, piece);
            }
            kit.speech.stop("dictation", &id).unwrap();
            kit.wait(&id, State::Finished);
            heard.lock().len()
        };
        assert_eq!(texts(0.000_2), 0, "{voice:?}: only Noura's sound and room");
        assert_eq!(texts(0.004), 1, "{voice:?}: a murmur after it still counts");
    }
}

#[test]
fn sound_voice_follows_device_setting_and_previews_when_idle() {
    let kit = kit();
    assert_eq!(kit.speech.sound(), DictationSound::Glass);

    kit.speech.preview_sound(SoundVoice::Felt);
    kit.speech.preview_sound(SoundVoice::Hum);
    assert_eq!(
        kit.stage.played_voices(),
        [
            (SoundVoice::Felt, Sound::Start),
            (SoundVoice::Hum, Sound::Start),
        ]
    );

    kit.speech.set_sound(DictationSound::Felt).unwrap();
    let id = kit.start("dictation").unwrap();
    // A preview stays silent while a microphone is open.
    kit.speech.preview_sound(SoundVoice::Glass);
    kit.speak(90);
    std::thread::sleep(SOUND_EVERY);
    kit.speech.stop("dictation", &id).unwrap();
    kit.wait(&id, State::Finished);
    assert_eq!(
        kit.stage.played_voices(),
        [
            (SoundVoice::Felt, Sound::Start),
            (SoundVoice::Hum, Sound::Start),
            (SoundVoice::Felt, Sound::Start),
            (SoundVoice::Felt, Sound::Stop),
        ]
    );

    kit.speech.set_sound(DictationSound::Off).unwrap();
    let before = kit.stage.played_voices().len();
    let id = kit.start("dictation").unwrap();
    kit.speak(90);
    kit.speech.stop("dictation", &id).unwrap();
    kit.wait(&id, State::Finished);
    assert_eq!(kit.stage.played_voices().len(), before, "Off plays nothing");
}

/// The real recorder over a microphone that plays a file at its own pace.
#[test]
fn the_recorder_keeps_every_word_from_the_first_sample() {
    use crate::audio::testing::FileMicrophone;
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("words.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    // A word from the very first sample, a pause, and another word.
    let mut writer = hound::WavWriter::create(&file, spec).unwrap();
    for n in 0..67_200 {
        let speaks = !(14_400..=52_800).contains(&n);
        let voice = (n as f32 * 0.02).sin() * if speaks { 9_000.0 } else { 6.0 };
        writer.write_sample(voice as i16).unwrap();
    }
    writer.finalize().unwrap();

    let record = |choice: Option<Choice>, bluetooth: bool| {
        let microphone = FileMicrophone::new(&file);
        let stage = Arc::new(Stage::default());
        stage.bluetooth.store(bluetooth, Ordering::SeqCst);
        let (folder, speech) =
            open_with(FakeEngine::default(), Arc::new(microphone.clone()), &stage);
        downloaded(folder.path());
        let microphone_only = vec![Source::Microphone];
        let id = match choice {
            Some(choice) => {
                speech.start_with_signals("dictation", microphone_only, None, None, None, choice)
            }
            None => speech.start("dictation", microphone_only, None, None, None),
        }
        .unwrap();
        microphone.play();
        speech.stop("dictation", &id).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while speech.read("dictation", &id).unwrap().state != State::Finished {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        if choice.is_some() {
            assert_eq!(stage.sounds(), [Sound::Start, Sound::Stop]);
        }
        let wav = speech.wav("dictation", &id).unwrap();
        hound::WavReader::new(std::io::Cursor::new(wav))
            .unwrap()
            .into_samples::<i16>()
            .map(|sample| sample.unwrap())
            .collect::<Vec<_>>()
    };
    let without = record(None, false);
    let loudest = |samples: &[i16]| samples.iter().map(|s| s.unsigned_abs()).max().unwrap();
    assert!(loudest(&without[..480]) > 4_000, "the first word is there");
    for bluetooth in [false, true] {
        let with = record(Some(BOTH), bluetooth);
        // Stopping can fall a chunk earlier or later. All before it is
        // the same, sample for sample.
        let both = with.len().min(without.len());
        assert!(both >= 21_000, "{both}");
        assert_eq!(with[..both], without[..both]);
    }
}

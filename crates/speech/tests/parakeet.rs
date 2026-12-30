//! The real engine through the speech service, as the Transcription
//! plugin records: `NOURA_PARAKEET_TEST=/path/to/models cargo test -p
//! speech --test parakeet -- --nocapture`. The folder must hold Parakeet
//! Ultra and Silero VAD; the test links them into a scratch folder, so it
//! never writes there. With no model picked, the service must choose the
//! downloaded one, cut `say`'s speech with Silero, and transcribe it while
//! it records, at full level and as quiet as a Bluetooth headset. It runs
//! on macOS only, where `say` makes the speech.
#![cfg(target_os = "macos")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use speech::audio::{FakeAudio, FakeBackend, Source};
use speech::catalog::{ONBOARDING_MODEL, VAD_MODEL, catalog};
use speech::engine::TranscribeCpp;
use speech::paste::Paster;
use speech::recording::State;
use speech::signals::{Choice, Player, Position, Sound, SoundVoice};
use speech::{Speech, SpeechConfig};

struct NoPaste;

impl Paster for NoPaste {
    fn paste(&self, _text: &str, _typing: bool) -> speech::Result<()> {
        Ok(())
    }

    fn copy(&self, _text: &str) -> speech::Result<()> {
        Ok(())
    }
}

/// `text` spoken by macOS's `say`, as 16 kHz mono samples.
fn spoken(folder: &std::path::Path, text: &str) -> Vec<f32> {
    let path = folder.join("spoken.wav");
    let status = std::process::Command::new("say")
        .arg("-o")
        .arg(&path)
        .args(["--data-format=LEI16@16000", text])
        .status()
        .expect("say runs");
    assert!(status.success());
    hound::WavReader::open(&path)
        .unwrap()
        .into_samples::<i16>()
        .map(|sample| f32::from(sample.unwrap()) / f32::from(i16::MAX))
        .collect()
}

#[test]
fn parakeet_ultra_transcribes_a_recording_with_no_model_picked() {
    record(1.0);
}

/// A Bluetooth headset's microphone can send speech this quiet.
#[test]
fn parakeet_ultra_transcribes_a_quiet_microphone() {
    record(0.003);
}

/// The start sound through speakers near the microphone, from a whisper of
/// it to louder than most laptops make it: no words of its own, and the
/// first word said over it stays.
#[test]
fn the_start_sound_adds_no_words_and_hides_none() {
    let Some((scratch, audio, speech)) = open() else {
        return;
    };
    let sound = start_sound();
    for gain in [0.02, 0.1, 0.4] {
        // A quiet room, a little noise and all.
        let mut room = noise(32_000);
        mix(&mut room, &sound, gain, 0);
        assert_eq!(dictate(&audio, &speech, &room), "", "at {gain}");
    }
    let words = spoken(scratch.path(), "Budget for two engineers.");
    let first = words.iter().position(|s| s.abs() > 0.02).unwrap();
    for gain in [0.0, 0.02, 0.1, 0.4] {
        // You speak a tenth of a second after the key goes down.
        let mut heard = noise(words.len() - first + 1_600);
        mix(&mut heard, &words[first..], 0.3, 1_600);
        mix(&mut heard, &sound, gain, 0);
        let text = dictate(&audio, &speech, &heard);
        eprintln!("the sound at {gain}: {text}");
        assert!(text.starts_with("budget"), "at {gain}: {text}");
        assert!(text.contains("engineers"), "at {gain}: {text}");
    }
}

/// The start sound as 16 kHz samples.
fn start_sound() -> Vec<f32> {
    let bytes = include_bytes!("../sounds/glass/start.wav");
    let mut reader = hound::WavReader::new(&bytes[..]).unwrap();
    let spec = reader.spec();
    let mono: Vec<f32> = reader
        .samples::<i16>()
        .map(|sample| f32::from(sample.unwrap()) / f32::from(i16::MAX))
        .collect::<Vec<_>>()
        .chunks(usize::from(spec.channels))
        .map(|frame| frame.iter().sum::<f32>() / frame.len() as f32)
        .collect();
    let step = spec.sample_rate as usize / 16_000;
    mono.chunks(step)
        .map(|piece| piece.iter().sum::<f32>() / piece.len() as f32)
        .collect()
}

/// A room's hiss, the same each time.
fn noise(length: usize) -> Vec<f32> {
    let mut seed = 1_u32;
    (0..length)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed as f32 / u32::MAX as f32 - 0.5) * 0.001
        })
        .collect()
}

fn mix(into: &mut [f32], sound: &[f32], gain: f32, at: usize) {
    for (sample, more) in into[at..].iter_mut().zip(sound) {
        *sample += more * gain;
    }
}

/// Dictate `samples` with the signals on, and return the text.
fn dictate(audio: &FakeAudio, speech: &Arc<Speech>, samples: &[f32]) -> String {
    let id = speech
        .start_with_signals(
            "dictation",
            vec![Source::Microphone],
            None,
            None,
            None,
            Choice {
                indicator: Some(Position::Top),
                sounds: true,
            },
        )
        .unwrap();
    for piece in samples.chunks(480) {
        audio.feed(Source::Microphone, piece);
        std::thread::sleep(Duration::from_millis(30));
    }
    speech.stop("dictation", &id).unwrap();
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        let snapshot = speech.read("dictation", &id).unwrap();
        if snapshot.state.ended() {
            assert_eq!(snapshot.state, State::Finished, "{:?}", snapshot.failure);
            let text: Vec<_> = snapshot.segments.iter().map(|s| s.text.trim()).collect();
            return text.join(" ").to_lowercase();
        }
        assert!(Instant::now() < deadline, "the recording never finished");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A player that plays nothing aloud, and takes as long as the sounds do.
struct Quiet;

impl Player for Quiet {
    fn play(&self, _: SoundVoice, _: Sound) {}

    fn length(&self, _: SoundVoice, _: Sound) -> Duration {
        Duration::from_millis(300)
    }

    fn over_bluetooth(&self) -> bool {
        false
    }
}

/// The speech service over the models in `NOURA_PARAKEET_TEST`.
fn open() -> Option<(tempfile::TempDir, Arc<FakeAudio>, Arc<Speech>)> {
    let Some(models) = std::env::var_os("NOURA_PARAKEET_TEST") else {
        eprintln!("Set NOURA_PARAKEET_TEST to a folder with Parakeet Ultra and Silero VAD.");
        return None;
    };
    let models = std::path::PathBuf::from(models);
    let scratch = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(scratch.path().join("models")).unwrap();
    for model in [
        catalog().model(ONBOARDING_MODEL).unwrap(),
        catalog().helper(VAD_MODEL).unwrap(),
    ] {
        std::os::unix::fs::symlink(
            models.join(&model.file.filename),
            scratch.path().join("models").join(&model.file.filename),
        )
        .unwrap();
    }
    let audio = FakeAudio::new();
    let speech = Speech::open(SpeechConfig {
        folder: scratch.path().to_owned(),
        engine: Arc::new(TranscribeCpp),
        audio: Arc::new(FakeBackend(audio.clone())),
        paster: Arc::new(NoPaste),
        indicator: Arc::new(speech::signals::NoIndicator),
        player: Arc::new(Quiet),
        catalog: catalog(),
        languages: Arc::new(|| vec!["en".to_owned()]),
        download: speech::download::DownloadOptions::default(),
        microphone_watch: None,
    });
    Some((scratch, audio, speech))
}

/// Record `say`'s speech at `gain` and check what Parakeet Ultra heard.
fn record(gain: f32) {
    let Some((scratch, audio, speech)) = open() else {
        return;
    };
    let id = speech
        .start("transcription", vec![Source::Microphone], None, None, None)
        .expect("a recording starts with the downloaded model");
    let words = spoken(
        scratch.path(),
        "Good morning everyone. Let's review the budget for the next quarter. \
         [[slnc 1500]] Then we will talk about hiring two engineers.",
    );
    let words: Vec<f32> = words.iter().map(|sample| sample * gain).collect();
    let started = Instant::now();
    let mut first_text = None;
    for piece in words.chunks(480) {
        audio.feed(Source::Microphone, piece);
        // As fast as the microphone would.
        std::thread::sleep(Duration::from_millis(30));
        if first_text.is_none()
            && !speech
                .read("transcription", &id)
                .unwrap()
                .segments
                .is_empty()
        {
            first_text = Some(started.elapsed());
        }
    }
    // A second of silence, then Stop.
    for _ in 0..33 {
        audio.feed(Source::Microphone, &[0.0; 480]);
        std::thread::sleep(Duration::from_millis(30));
    }
    eprintln!("text arrived while recording after {first_text:?}");
    assert!(
        first_text.is_some(),
        "no text arrived while recording: {:?}",
        speech.read("transcription", &id).unwrap()
    );
    speech.stop("transcription", &id).unwrap();
    let deadline = Instant::now() + Duration::from_secs(120);
    let snapshot = loop {
        let snapshot = speech.read("transcription", &id).unwrap();
        if snapshot.state.ended() {
            break snapshot;
        }
        assert!(Instant::now() < deadline, "the recording never finished");
        std::thread::sleep(Duration::from_millis(50));
    };
    eprintln!("{snapshot:#?}");
    assert_eq!(snapshot.state, State::Finished, "{:?}", snapshot.failure);
    let text: String = snapshot
        .segments
        .iter()
        .map(|segment| segment.text.to_lowercase())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(text.contains("budget"), "{text}");
    assert!(text.contains("engineers"), "{text}");
}

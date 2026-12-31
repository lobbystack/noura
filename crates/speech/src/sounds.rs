//! Noura's sounds, played through the library the recorder already uses.
//!
//! The three voices under `sounds/` (`glass`, `felt`, `hum`) come from
//! `scripts/dictation-sounds.rs`.
//!
//! Each sound opens the default output for as long as it plays, so it
//! follows the output and the volume you use now, and Noura holds no
//! audio device in between. It mixes with what other apps play.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};

use crate::signals::{Player, Sound, SoundVoice};

struct VoiceBytes {
    start: &'static [u8],
    stop: &'static [u8],
    nothing: &'static [u8],
}

const GLASS: VoiceBytes = VoiceBytes {
    start: include_bytes!("../sounds/glass/start.wav"),
    stop: include_bytes!("../sounds/glass/stop.wav"),
    nothing: include_bytes!("../sounds/glass/nothing.wav"),
};
const FELT: VoiceBytes = VoiceBytes {
    start: include_bytes!("../sounds/felt/start.wav"),
    stop: include_bytes!("../sounds/felt/stop.wav"),
    nothing: include_bytes!("../sounds/felt/nothing.wav"),
};
const HUM: VoiceBytes = VoiceBytes {
    start: include_bytes!("../sounds/hum/start.wav"),
    stop: include_bytes!("../sounds/hum/stop.wav"),
    nothing: include_bytes!("../sounds/hum/nothing.wav"),
};

fn voice_bytes(voice: SoundVoice) -> &'static VoiceBytes {
    match voice {
        SoundVoice::Glass => &GLASS,
        SoundVoice::Felt => &FELT,
        SoundVoice::Hum => &HUM,
    }
}

#[cfg(test)]
pub(crate) fn start_bytes(voice: SoundVoice) -> &'static [u8] {
    voice_bytes(voice).start
}

/// How long the output stays open after a sound, for what the device still
/// holds.
const TAIL: Duration = Duration::from_millis(200);

/// Mono audio and its rate.
struct Clip {
    samples: Vec<f32>,
    rate: u32,
}

impl Clip {
    fn read(bytes: &[u8]) -> Option<Self> {
        let reader = hound::WavReader::new(bytes).ok()?;
        let spec = reader.spec();
        if spec.channels != 1 || spec.sample_format != hound::SampleFormat::Int {
            return None;
        }
        let full = (1i64 << (spec.bits_per_sample - 1)) as f32;
        Some(Self {
            samples: reader
                .into_samples::<i32>()
                .map(|sample| sample.map(|sample| sample as f32 / full))
                .collect::<Result<_, _>>()
                .ok()?,
            rate: spec.sample_rate,
        })
    }

    fn length(&self) -> Duration {
        Duration::from_secs_f64(self.samples.len() as f64 / f64::from(self.rate))
    }

    /// The sample at frame `frame` of a device that runs at `rate`. The
    /// sounds hold nothing near half their rate, so a straight line
    /// between two samples is enough.
    fn at(&self, frame: usize, rate: u32) -> Option<f32> {
        let place = frame as f64 * f64::from(self.rate) / f64::from(rate);
        let index = place as usize;
        let here = *self.samples.get(index)?;
        let next = self.samples.get(index + 1).copied().unwrap_or(0.0);
        Some(here + (next - here) * place.fract() as f32)
    }
}

/// The WAV file `bytes` at `rate`, for the tests.
#[cfg(test)]
pub(crate) fn samples_at(bytes: &[u8], rate: u32) -> Vec<f32> {
    let clip = Clip::read(bytes).expect("a mono WAV file");
    (0..).map_while(|frame| clip.at(frame, rate)).collect()
}

fn clip(voice: SoundVoice, sound: Sound) -> Option<&'static Clip> {
    static CLIPS: OnceLock<[[Option<Clip>; 3]; 3]> = OnceLock::new();
    let clips = CLIPS.get_or_init(|| {
        [SoundVoice::Glass, SoundVoice::Felt, SoundVoice::Hum].map(|voice| {
            let bytes = voice_bytes(voice);
            [bytes.start, bytes.stop, bytes.nothing].map(Clip::read)
        })
    });
    let voice_index = match voice {
        SoundVoice::Glass => 0,
        SoundVoice::Felt => 1,
        SoundVoice::Hum => 2,
    };
    let sound_index = match sound {
        Sound::Start => 0,
        Sound::Stop => 1,
        Sound::Nothing => 2,
    };
    clips[voice_index][sound_index].as_ref()
}

/// The computer's default output.
#[derive(Default)]
pub struct SystemPlayer {
    /// Whether the last sound went to a Bluetooth device. Asking the
    /// system takes a moment that the end of a recording can't wait for.
    bluetooth: Arc<AtomicBool>,
}

impl Player for SystemPlayer {
    fn play(&self, voice: SoundVoice, sound: Sound) {
        let Some(clip) = clip(voice, sound) else {
            return;
        };
        let bluetooth = self.bluetooth.clone();
        let spawned = std::thread::Builder::new()
            .name("noura-sound".into())
            .spawn(move || {
                if let Err(error) = play(clip) {
                    // No output, or one another app holds: the recording
                    // goes on without a sound.
                    tracing::info!(%error, "a sound didn't play");
                }
                bluetooth.store(over_bluetooth(), Ordering::Relaxed);
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "a sound has no thread");
        }
    }

    fn length(&self, voice: SoundVoice, sound: Sound) -> Duration {
        clip(voice, sound).map_or(Duration::ZERO, Clip::length)
    }

    fn over_bluetooth(&self) -> bool {
        self.bluetooth.load(Ordering::Relaxed)
    }
}

#[cfg(target_os = "macos")]
fn over_bluetooth() -> bool {
    use cidre::core_audio as ca;
    ca::System::default_output_device()
        .and_then(|device| {
            device.prop::<ca::DeviceTransportType>(
                &ca::PropSelector::DEVICE_TRANSPORT_TYPE.global_addr(),
            )
        })
        .is_ok_and(|kind| {
            kind == ca::DeviceTransportType::BLUETOOTH
                || kind == ca::DeviceTransportType::BLUETOOTH_LE
        })
}

#[cfg(not(target_os = "macos"))]
fn over_bluetooth() -> bool {
    let Some(device) = output() else {
        return false;
    };
    // PulseAudio and PipeWire name BlueZ's outputs `bluez_output.…`, and
    // Windows says how the device connects.
    device.id().is_ok_and(|id| id.id().starts_with("bluez"))
        || device
            .description()
            .is_ok_and(|description| description.interface_type() == cpal::InterfaceType::Bluetooth)
}

/// The output the system uses: on Linux the sound server's when one runs,
/// as for the recorder.
fn output() -> Option<cpal::Device> {
    #[cfg(target_os = "linux")]
    if let Some(device) = cpal::host_from_id(cpal::HostId::PulseAudio)
        .ok()
        .and_then(|host| host.default_output_device())
    {
        return Some(device);
    }
    cpal::default_host().default_output_device()
}

fn play(clip: &'static Clip) -> Result<(), cpal::Error> {
    let Some(device) = output() else {
        return Err(cpal::ErrorKind::DeviceNotAvailable.into());
    };
    let supported = device.default_output_config()?;
    let config = supported.config();
    match supported.sample_format() {
        SampleFormat::F32 => run::<f32>(&device, config, clip),
        SampleFormat::I16 => run::<i16>(&device, config, clip),
        SampleFormat::I24 => run::<cpal::I24>(&device, config, clip),
        SampleFormat::I32 => run::<i32>(&device, config, clip),
        SampleFormat::U8 => run::<u8>(&device, config, clip),
        SampleFormat::U16 => run::<u16>(&device, config, clip),
        SampleFormat::F64 => run::<f64>(&device, config, clip),
        _ => Err(cpal::ErrorKind::UnsupportedConfig.into()),
    }
}

fn run<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    clip: &'static Clip,
) -> Result<(), cpal::Error> {
    let channels = usize::from(config.channels.max(1));
    let rate = config.sample_rate;
    let (done, ended) = std::sync::mpsc::channel();
    let (mut frame, mut over) = (0, false);
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            for out in data.chunks_mut(channels) {
                let sample = clip.at(frame, rate);
                if sample.is_none() && !over {
                    over = true;
                    let _ = done.send(());
                }
                frame += 1;
                out.fill(T::from_sample(sample.unwrap_or(0.0)));
            }
        },
        |error| tracing::debug!(%error, "a sound's output stopped"),
        Some(Duration::from_secs(2)),
    )?;
    stream.play()?;
    // An output that never asks for audio ends here too.
    let _ = ended.recv_timeout(clip.length() + Duration::from_secs(1));
    std::thread::sleep(TAIL);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_short_soft_and_starts_and_ends_in_silence() {
        for voice in SoundVoice::ALL {
            for sound in [Sound::Start, Sound::Stop, Sound::Nothing] {
                let clip = clip(voice, sound).expect("a mono WAV file");
                assert!(
                    clip.length() < Duration::from_millis(500),
                    "{voice:?} {sound:?}"
                );
                let peak = clip.samples.iter().fold(0f32, |most, s| most.max(s.abs()));
                assert!(
                    (0.03..0.3).contains(&peak),
                    "{voice:?} {sound:?} peaks at {peak}"
                );
                assert!(
                    clip.samples[0].abs() < 0.002,
                    "{voice:?} {sound:?} starts with a click"
                );
                let last = clip.samples.last().unwrap().abs();
                assert!(last < 0.002, "{voice:?} {sound:?} ends with a click");
            }
        }
        assert_ne!(GLASS.start, FELT.start);
        assert_ne!(GLASS.start, HUM.start);
        assert_ne!(FELT.start, HUM.start);
    }

    #[test]
    fn a_sound_keeps_its_length_at_any_rate() {
        for voice in SoundVoice::ALL {
            let clip = clip(voice, Sound::Start).unwrap();
            for rate in [16_000u32, 44_100, 48_000, 96_000] {
                let frames = (0..)
                    .take_while(|frame| clip.at(*frame, rate).is_some())
                    .count();
                let seconds = frames as f64 / f64::from(rate);
                assert!(
                    (seconds - clip.length().as_secs_f64()).abs() < 0.001,
                    "{voice:?} {rate}"
                );
            }
        }
    }
}

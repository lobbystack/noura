//! Makes Dictation's sounds from arithmetic alone: no samples and nobody
//! else's audio. It uses only the standard library, so rustc builds it:
//!
//! ```sh
//! rustc -O --edition 2024 scripts/dictation-sounds.rs -o "$TMPDIR/dictation-sounds"
//! "$TMPDIR/dictation-sounds" <folder>
//! ```
//!
//! It writes three characters, each a folder of `start.wav`, `stop.wav` and
//! `nothing.wav`: 48 kHz, mono, 16-bit. The same script writes the same
//! bytes every time.
//!
//! In every character, start rises and stop falls over the same two notes,
//! and nothing is the lower note alone, quieter. Every note opens and closes
//! on a raised cosine, so no file clicks, and almost all of the energy sits
//! between 400 Hz and 2 kHz, where small speakers still play and
//! headphones don't sting.

use std::{f64::consts::TAU, fs, io, path::Path};

const RATE: f64 = 48_000.0;

/// One overtone: its frequency over the note's, its level under it and how
/// long it rings compared with it.
struct Partial(f64, f64, f64);

/// How a character's notes sound.
struct Voice {
    name: &'static str,
    /// Start's two notes, in hertz.
    low: f64,
    high: f64,
    /// Seconds from the first note to the second.
    step: f64,
    /// Seconds a note takes to open, and to fall to 37%.
    attack: f64,
    decay: f64,
    partials: &'static [Partial],
    /// Where a note's pitch begins, over its own, and the seconds it takes
    /// to come most of the way.
    bend: (f64, f64),
    /// The level of the soft knock under each note.
    knock: f64,
    /// The peak of start and stop, over full scale.
    peak: f64,
}

/// A felt-covered key: a rounded touch, then a short, woody ring.
const FELT: Voice = Voice {
    name: "felt",
    low: 440.0,
    high: 659.26,
    step: 0.075,
    attack: 0.011,
    decay: 0.07,
    partials: &[
        Partial(1.0, 1.0, 1.0),
        Partial(2.003, 0.34, 0.62),
        Partial(3.01, 0.10, 0.42),
        Partial(4.03, 0.035, 0.3),
    ],
    bend: (1.0, 0.01),
    knock: 1.1,
    peak: 0.2,
};

/// A drop of glass: each note slides up into place and rings clear.
const GLASS: Voice = Voice {
    name: "glass",
    low: 659.26,
    high: 987.77,
    step: 0.075,
    attack: 0.018,
    decay: 0.065,
    partials: &[
        Partial(1.0, 1.0, 1.0),
        Partial(2.756, 0.085, 0.55),
        Partial(5.404, 0.012, 0.3),
    ],
    bend: (0.8, 0.014),
    knock: 0.0,
    peak: 0.15,
};

/// A hum: two notes that swell and melt together, with no touch at all.
const HUM: Voice = Voice {
    name: "hum",
    low: 493.88,
    high: 659.26,
    step: 0.07,
    attack: 0.05,
    decay: 0.075,
    partials: &[
        Partial(1.0, 0.8, 1.0),
        Partial(1.004, 0.25, 1.0),
        Partial(2.0, 0.24, 0.8),
        Partial(3.0, 0.07, 0.6),
    ],
    bend: (1.0, 0.01),
    knock: 0.0,
    peak: 0.18,
};

/// How much quieter nothing is than start.
const NOTHING: f64 = 0.5;

/// Half a cosine from 0 to 1 as `x` goes from 0 to 1.
fn ease(x: f64) -> f64 {
    0.5 - 0.5 * (x.clamp(0.0, 1.0) * TAU / 2.0).cos()
}

/// Add a note of `pitch` at `level` to `out`, `at` seconds in.
fn note(out: &mut [f64], voice: &Voice, pitch: f64, at: f64, level: f64) {
    let first = (at * RATE) as usize;
    let mut phase = 0.0;
    // The knock's noise, from a small generator with a fixed seed, and the
    // two low-pass filters that keep only its body.
    let mut seed = 0x2545_f491_u32;
    let (mut one, mut two) = (0.0, 0.0);
    for (index, sample) in out.iter_mut().skip(first).enumerate() {
        let t = index as f64 / RATE;
        let bend = 1.0 - (1.0 - voice.bend.0) * (-t / voice.bend.1).exp();
        phase += pitch * bend / RATE;
        let open = ease(t / voice.attack);
        let ring = (t - voice.attack).max(0.0);
        for Partial(ratio, gain, length) in voice.partials {
            let fall = (-ring / (voice.decay * length)).exp();
            *sample += level * gain * open * fall * (TAU * phase * ratio).sin();
        }
        if voice.knock > 0.0 && t < 0.08 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let noise = f64::from(seed) / f64::from(u32::MAX) * 2.0 - 1.0;
            let pass = 1.0 - (-TAU * 420.0 / RATE).exp();
            one += pass * (noise - one);
            two += pass * (one - two);
            let shape = ease(t / 0.006) * (-t / 0.012).exp();
            *sample += level * voice.knock * 6.0 * two * shape;
        }
    }
}

/// `notes` as one sound that peaks at `peak` and ends in silence.
fn sound(voice: &Voice, notes: &[(f64, f64, f64)], peak: f64) -> Vec<f64> {
    let last = notes.iter().map(|note| note.1).fold(0.0, f64::max);
    let length = last + voice.attack + voice.decay * 4.5;
    let mut out = vec![0.0; (length * RATE) as usize];
    for (pitch, at, level) in notes {
        note(&mut out, voice, *pitch, *at, *level);
    }
    let close = (0.06 * RATE) as usize;
    let count = out.len();
    for (index, sample) in out.iter_mut().enumerate() {
        *sample *= ease((count - 1 - index) as f64 / close as f64);
    }
    let most = out.iter().fold(0.0_f64, |most, s| most.max(s.abs()));
    out.iter().map(|sample| sample / most * peak).collect()
}

fn write(path: &Path, samples: &[f64]) -> io::Result<()> {
    let rate = RATE as u32;
    let size = samples.len() as u32 * 2;
    let mut bytes = Vec::with_capacity(44 + size as usize);
    bytes.extend(b"RIFF");
    bytes.extend((36 + size).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(rate.to_le_bytes());
    bytes.extend((rate * 2).to_le_bytes());
    bytes.extend(2_u16.to_le_bytes());
    bytes.extend(16_u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(size.to_le_bytes());
    for sample in samples {
        bytes.extend(((sample * 32_767.0).round() as i16).to_le_bytes());
    }
    fs::write(path, bytes)
}

fn main() -> io::Result<()> {
    let Some(folder) = std::env::args_os().nth(1) else {
        eprintln!("Name the folder to write the sounds in.");
        std::process::exit(2);
    };
    for voice in [&FELT, &GLASS, &HUM] {
        let folder = Path::new(&folder).join(voice.name);
        fs::create_dir_all(&folder)?;
        let (low, high, step) = (voice.low, voice.high, voice.step);
        let start = sound(voice, &[(low, 0.0, 0.8), (high, step, 1.0)], voice.peak);
        let stop = sound(voice, &[(high, 0.0, 0.8), (low, step, 1.0)], voice.peak);
        let nothing = sound(voice, &[(low, 0.0, 1.0)], voice.peak * NOTHING);
        write(&folder.join("start.wav"), &start)?;
        write(&folder.join("stop.wav"), &stop)?;
        write(&folder.join("nothing.wav"), &nothing)?;
    }
    Ok(())
}

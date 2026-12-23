//! The small window that shows a recording above every app. It opens when
//! a recording begins and closes once the pill has left, and a thread of
//! its own draws it meanwhile, so it moves while Noura's windows are
//! hidden, closed or busy. Between recordings nothing of it exists.
//!
//! The window never takes the keyboard or a click, and stays out of the
//! Dock, the taskbar and the window switcher. Each system has its own:
//! a panel on macOS, a layered window on Windows, an override-redirect
//! window under X11, and a layer-shell surface under Wayland where the
//! desktop has layer shell.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
mod x11;

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "macos")]
use macos as system;
#[cfg(target_os = "windows")]
use windows as system;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};

use app_core::i18n::Lang;
use app_ui::recording_canvas::{Bitmap, RecordingCanvas};
use app_ui::recording_pill::{Edge, INSET, Look, Phase, WINDOW};
use app_ui::theme::prefers_reduced_motion;
use eframe::egui;
use speech::signals::{self, Indicator, Message, Position, Sight, Sights};

const FRAME: Duration = Duration::from_micros(16_667);
/// How often the window checks that its screen is still there.
const CHECK: Duration = Duration::from_millis(400);
/// From the pill to the screen's edge, or to the menu bar or taskbar.
const MARGIN: f32 = 8.0;

/// One system's window, which lives on the thread that draws it.
trait Window: Sized {
    /// Open a window at `edge` of the screen you work on. It shows once
    /// something is put in it.
    fn open(edge: Edge) -> Option<Self>;

    /// Pixels per point of its screen.
    fn scale(&self) -> f32;

    /// Show `bitmap`, which is as large as the window.
    fn put(&mut self, bitmap: &Bitmap);

    /// Follow a screen that changed or went away. Returns `false` once
    /// the window can't show.
    fn check(&mut self) -> bool;

    /// Read `words` out to someone who uses a screen reader.
    fn announce(&mut self, words: &str);
}

/// The language the pill's words are in, as the windows last had it.
static LANGUAGE: AtomicU8 = AtomicU8::new(0);

/// Follow the language you chose in Settings.
pub fn set_language(lang: Lang) {
    let index = match lang {
        Lang::En => 0,
        Lang::Fr => 1,
        Lang::Es => 2,
    };
    LANGUAGE.store(index, Ordering::Relaxed);
}

fn language() -> Lang {
    match LANGUAGE.load(Ordering::Relaxed) {
        1 => Lang::Fr,
        2 => Lang::Es,
        _ => Lang::En,
    }
}

/// The pill's words for `message`.
fn words(message: Message, lang: Lang) -> &'static str {
    match message {
        Message::NothingHeard => lang.pick("Nothing heard", "Rien entendu", "No se oyó nada"),
        Message::NoModel => lang.pick(
            "Download a speech model",
            "Téléchargez un modèle vocal",
            "Descarga un modelo de voz",
        ),
        Message::NotRecorded => lang.pick(
            "Can't record",
            "Enregistrement impossible",
            "No se puede grabar",
        ),
        Message::NotTranscribed => lang.pick(
            "Couldn't transcribe",
            "Transcription impossible",
            "No se pudo transcribir",
        ),
        Message::NotPasted => lang.pick("Couldn't paste", "Collage impossible", "No se pudo pegar"),
    }
}

/// The indicator above every app.
pub struct RecordingWindow {
    /// The windows' context, for the theme and reduced motion.
    ctx: egui::Context,
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    /// A window shows, or is about to.
    running: parking_lot::Mutex<bool>,
    /// What to read out next.
    announcement: parking_lot::Mutex<Option<String>>,
    /// Whether the last window opened, so a desktop that refuses one is
    /// logged once.
    refused: AtomicBool,
}

impl RecordingWindow {
    pub fn new(ctx: egui::Context) -> Self {
        Self {
            ctx,
            shared: Arc::default(),
        }
    }
}

impl Indicator for RecordingWindow {
    fn available(&self) -> bool {
        system::available()
    }

    fn show(&self, sights: Sights) {
        {
            let mut running = self.shared.running.lock();
            if *running {
                return;
            }
            *running = true;
        }
        let (ctx, shared) = (self.ctx.clone(), self.shared.clone());
        let spawned = std::thread::Builder::new()
            .name("noura-recording-pill".into())
            .spawn(move || {
                run::<system::SystemWindow>(&ctx, &shared, &sights);
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "the recording indicator has no thread");
            *self.shared.running.lock() = false;
        }
    }

    fn announce(&self, message: Option<Message>) {
        let lang = language();
        let said = message.map_or_else(
            || lang.pick("Dictated", "Texte dicté", "Texto dictado"),
            |message| words(message, lang),
        );
        // The window reads it out while it shows, as it does for the
        // seconds after a recording.
        if *self.shared.running.lock() {
            *self.shared.announcement.lock() = Some(said.to_owned());
        }
    }
}

/// Show windows until `sights` has nothing more to show.
fn run<W: Window>(ctx: &egui::Context, shared: &Shared, sights: &Sights) {
    let theme = ctx.theme();
    let still = prefers_reduced_motion(ctx);
    loop {
        if let Some(sight) = sights() {
            let edge = edge(sight.position);
            if let Some(mut window) = W::open(edge) {
                draw(&mut window, edge, theme, still, shared, sights);
            } else {
                if !shared.refused.swap(true, Ordering::Relaxed) {
                    tracing::warn!("this desktop opened no window for the recording indicator");
                }
                // The next recording tries again.
                *shared.running.lock() = false;
                return;
            }
        }
        // A recording that began as the pill left found this thread
        // running and left it the showing.
        let mut running = shared.running.lock();
        if sights().is_none() {
            *running = false;
            *shared.announcement.lock() = None;
            return;
        }
    }
}

fn edge(position: Position) -> Edge {
    match position {
        Position::Top => Edge::Top,
        Position::Bottom => Edge::Bottom,
    }
}

fn look(sight: Option<Sight>, edge: Edge, lang: Lang) -> Look<'static> {
    // A recording at the other edge gets a window of its own once this
    // one has left.
    let Some(sight) = sight.filter(|sight| self::edge(sight.position) == edge) else {
        return Look {
            phase: Phase::Gone,
            hands_free: None,
            next: false,
            label: None,
            edge,
        };
    };
    Look {
        phase: match sight.phase {
            signals::Phase::Starting => Phase::Starting,
            signals::Phase::Listening { level } => Phase::Listening { level },
            signals::Phase::Transcribing => Phase::Transcribing,
            signals::Phase::Message(message) => Phase::Message {
                text: words(message, lang),
                problem: message != Message::NothingHeard,
            },
        },
        hands_free: sight.hands_free,
        next: sight.next,
        label: sight
            .preview
            .then(|| lang.pick("Preview", "Aperçu", "Vista previa")),
        edge,
    }
}

/// Draw `window` until the pill has left it.
fn draw<W: Window>(
    window: &mut W,
    edge: Edge,
    theme: egui::Theme,
    still: bool,
    shared: &Shared,
    sights: &Sights,
) {
    let mut canvas = RecordingCanvas::new(theme, still, window.scale());
    let mut shown: Vec<u8> = Vec::new();
    let mut last = Instant::now();
    let mut checked = last;
    let mut leaving = false;
    loop {
        let now = Instant::now();
        if now.duration_since(checked) >= CHECK {
            checked = now;
            if !window.check() {
                return;
            }
        }
        canvas.set_scale(window.scale());
        let mut look = look(sights(), edge, language());
        // A pill on its way out leaves fully, so a flicker of sights at
        // the other edge can't keep it.
        leaving |= look.phase == Phase::Gone;
        if leaving {
            look.phase = Phase::Gone;
        }
        let shows = canvas.frame(&look, now.duration_since(last).as_secs_f32());
        last = now;
        if canvas.bitmap().rgba != shown {
            window.put(canvas.bitmap());
            shown.clone_from(&canvas.bitmap().rgba);
        }
        let words = shared.announcement.lock().take();
        if let Some(words) = words {
            window.announce(&words);
        }
        if !shows {
            return;
        }
        std::thread::sleep(FRAME.saturating_sub(now.elapsed()));
    }
}

/// A rectangle in one screen's units.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Area {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// Where a window's top left corner goes, with y running down, so its
/// pill sits in the middle of `free`, the screen without its menu bar,
/// notch and taskbar. `unit` is how many of the screen's units a point
/// takes.
fn place(free: Area, edge: Edge, unit: f64) -> (f64, f64) {
    let (width, height) = (f64::from(WINDOW.x) * unit, f64::from(WINDOW.y) * unit);
    let gap = f64::from(MARGIN - INSET) * unit;
    let x = free.x + (free.width - width) / 2.0;
    let y = match edge {
        Edge::Top => free.y + gap,
        Edge::Bottom => free.y + free.height - height - gap,
    };
    (x.round(), y.round())
}

/// `rgba` as the BGRA bytes Windows and X11 take.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn to_bgra(rgba: &[u8], bgra: &mut [u8]) {
    for (from, to) in rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(bgra.as_chunks_mut::<4>().0)
    {
        to.copy_from_slice(&[from[2], from[1], from[0], from[3]]);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use parking_lot::Mutex;

    use super::*;

    /// What the fake windows did, in order.
    static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
    static LOST_AFTER: AtomicUsize = AtomicUsize::new(usize::MAX);
    /// The fake log is shared, so these tests take turns.
    static TURN: Mutex<()> = Mutex::new(());

    struct FakeWindow {
        checks: usize,
        drew: bool,
    }

    impl Window for FakeWindow {
        fn open(edge: Edge) -> Option<Self> {
            LOG.lock().push(format!("open {edge:?}"));
            Some(Self {
                checks: 0,
                drew: false,
            })
        }

        fn scale(&self) -> f32 {
            1.0
        }

        fn put(&mut self, bitmap: &Bitmap) {
            let empty = bitmap.rgba.iter().all(|value| *value == 0);
            if self.drew && empty {
                LOG.lock().push("empty".into());
            }
            self.drew |= !empty;
        }

        fn check(&mut self) -> bool {
            self.checks += 1;
            self.checks < LOST_AFTER.load(Ordering::SeqCst)
        }

        fn announce(&mut self, words: &str) {
            LOG.lock().push(format!("say {words}"));
        }
    }

    impl Drop for FakeWindow {
        fn drop(&mut self) {
            LOG.lock().push("close".into());
        }
    }

    fn sight(position: Position, phase: signals::Phase) -> Sight {
        Sight {
            position,
            phase,
            hands_free: None,
            next: false,
            preview: false,
        }
    }

    /// Show each sight for its milliseconds, then nothing.
    fn play(shared: &Shared, script: Vec<(u64, Option<Sight>)>) -> Vec<String> {
        LOG.lock().clear();
        *shared.running.lock() = true;
        let began = Instant::now();
        let sights: Sights = Arc::new(move || {
            let mut left = began.elapsed().as_millis() as u64;
            for (ms, sight) in &script {
                if left < *ms {
                    return *sight;
                }
                left -= ms;
            }
            None
        });
        run::<FakeWindow>(&egui::Context::default(), shared, &sights);
        assert!(!*shared.running.lock(), "nothing runs once the pill left");
        LOG.lock().clone()
    }

    const LISTENING: signals::Phase = signals::Phase::Listening { level: 0.5 };

    #[test]
    fn a_window_opens_for_a_recording_and_closes_empty_once_it_ends() {
        let _turn = TURN.lock();
        let log = play(
            &Shared::default(),
            vec![(150, Some(sight(Position::Top, LISTENING)))],
        );
        assert_eq!(log, ["open Top", "empty", "close"]);
    }

    #[test]
    fn a_recording_at_the_other_edge_gets_its_window_after_the_first_leaves() {
        let _turn = TURN.lock();
        let log = play(
            &Shared::default(),
            vec![
                (150, Some(sight(Position::Top, LISTENING))),
                (900, Some(sight(Position::Bottom, LISTENING))),
            ],
        );
        assert_eq!(
            log,
            [
                "open Top",
                "empty",
                "close",
                "open Bottom",
                "empty",
                "close"
            ]
        );
    }

    #[test]
    fn a_recording_that_begins_while_the_pill_leaves_shows() {
        let _turn = TURN.lock();
        let log = play(
            &Shared::default(),
            vec![
                (150, Some(sight(Position::Top, LISTENING))),
                (60, None),
                (900, Some(sight(Position::Top, LISTENING))),
            ],
        );
        assert_eq!(
            log,
            ["open Top", "empty", "close", "open Top", "empty", "close"]
        );
    }

    #[test]
    fn a_window_that_loses_its_screen_opens_again() {
        let _turn = TURN.lock();
        LOST_AFTER.store(1, Ordering::SeqCst);
        let log = play(
            &Shared::default(),
            vec![(600, Some(sight(Position::Top, LISTENING)))],
        );
        LOST_AFTER.store(usize::MAX, Ordering::SeqCst);
        assert_eq!(log[..3], ["open Top", "close", "open Top"]);
        assert_eq!(log.last().map(String::as_str), Some("close"));
    }

    #[test]
    fn an_outcome_is_read_out_only_while_the_pill_shows() {
        let _turn = TURN.lock();
        let window = RecordingWindow::new(egui::Context::default());
        window.announce(Some(Message::NothingHeard));
        assert!(window.shared.announcement.lock().is_none());
        *window.shared.running.lock() = true;
        window.announce(Some(Message::NothingHeard));
        let log = play(
            &window.shared,
            vec![(
                60,
                Some(sight(
                    Position::Top,
                    signals::Phase::Message(Message::NothingHeard),
                )),
            )],
        );
        assert_eq!(log[1], "say Nothing heard");
    }

    #[test]
    fn the_pill_sits_in_the_middle_clear_of_the_menu_bar_the_notch_and_the_dock() {
        let pill = |free: Area, edge: Edge, unit: f64| {
            let (x, y) = place(free, edge, unit);
            let middle = x + f64::from(WINDOW.x) * unit / 2.0;
            let top = y + f64::from(INSET) * unit;
            let bottom = y + f64::from(WINDOW.y - INSET) * unit;
            (middle, top, bottom)
        };
        // A laptop with a notch: 38 points of menu bar, and a Dock.
        let free = Area {
            x: 0.0,
            y: 38.0,
            width: 1512.0,
            height: 982.0 - 38.0 - 70.0,
        };
        let (middle, top, _) = pill(free, Edge::Top, 1.0);
        assert_eq!((middle, top), (756.0, 46.0));
        let (_, _, bottom) = pill(free, Edge::Bottom, 1.0);
        assert_eq!(bottom, 982.0 - 70.0 - 8.0);
        // A second screen left of the first, at one and a half pixels a
        // point.
        let free = Area {
            x: -2880.0,
            y: -200.0,
            width: 2880.0,
            height: 1620.0,
        };
        let (middle, top, _) = pill(free, Edge::Top, 1.5);
        assert_eq!((middle, top), (-1440.0, -188.0));
    }

    /// Raw premultiplied RGBA, 640 by 168 pixels each, in `NOURA_RENDERS`.
    #[test]
    #[ignore = "writes pictures of the pill's messages to look at"]
    fn the_messages_render() {
        let out = std::path::PathBuf::from(std::env::var_os("NOURA_RENDERS").unwrap());
        std::fs::create_dir_all(&out).unwrap();
        for (theme, name) in [(egui::Theme::Light, "light"), (egui::Theme::Dark, "dark")] {
            for (lang, code) in [(Lang::En, "en"), (Lang::Fr, "fr"), (Lang::Es, "es")] {
                let message = signals::Phase::Message(Message::NoModel);
                let look = look(Some(sight(Position::Top, message)), Edge::Top, lang);
                let mut canvas = RecordingCanvas::new(theme, false, 2.0);
                for _ in 0..90 {
                    canvas.frame(&look, 1.0 / 60.0);
                }
                let file = out.join(format!("no-model-{code}-{name}.rgba"));
                std::fs::write(file, &canvas.bitmap().rgba).unwrap();
            }
        }
    }

    #[test]
    fn the_pill_says_only_what_the_recording_does() {
        let shown = |phase| look(Some(sight(Position::Top, phase)), Edge::Top, Lang::Fr).phase;
        assert_eq!(shown(signals::Phase::Starting), Phase::Starting);
        assert_eq!(
            shown(signals::Phase::Message(Message::NotTranscribed)),
            Phase::Message {
                text: "Transcription impossible",
                problem: true
            }
        );
        assert_eq!(
            shown(signals::Phase::Message(Message::NoModel)),
            Phase::Message {
                text: "Téléchargez un modèle vocal",
                problem: true
            }
        );
        assert_eq!(look(None, Edge::Top, Lang::En).phase, Phase::Gone);
        let mut preview = sight(Position::Top, LISTENING);
        preview.preview = true;
        assert_eq!(
            look(Some(preview), Edge::Top, Lang::En).label,
            Some("Preview")
        );
    }
}

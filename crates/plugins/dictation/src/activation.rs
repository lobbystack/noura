//! How the dictation shortcut's presses and releases start and stop a
//! recording, in four activation modes:
//!
//! - hold or double-tap (default): a release after a hold of at least
//!   [`HOLD_THRESHOLD_MS`] stops and pastes; a quick double-tap within
//!   [`DOUBLE_TAP_WINDOW_MS`] locks hands-free until the next press; a
//!   single short tap cancels quietly so brushing the key never dictates
//! - hold (`push-to-talk`): every release stops and pastes
//! - tap (`toggle`): releases do nothing, and the next press stops and pastes
//! - double-tap: two quick taps lock hands-free until the next press; a
//!   single tap or hold does nothing
//!
//! A chord cancellation (for example typing `⌥+e` while holding bare Option)
//! cancels any in-progress press or unlocked recording and clears tap state
//! so chorded typing never dictates or triggers a double-tap.

/// How the shortcut starts and stops a recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Mode {
    /// Hold to talk, or double-tap to talk hands-free. New default.
    #[default]
    HoldOrDoubleTap,
    /// Hold to talk, let go to paste.
    PushToTalk,
    /// Tap to talk hands-free, tap again to paste.
    Toggle,
    /// Double-tap to talk hands-free, tap again to paste.
    DoubleTap,
}

impl Mode {
    /// Each mode, its value in the settings file and its label.
    pub(crate) const ALL: [(Self, &'static str, &'static str); 4] = [
        (
            Self::HoldOrDoubleTap,
            "hold-or-double-tap",
            "Hold or double-tap",
        ),
        (Self::PushToTalk, "push-to-talk", "Hold"),
        (Self::Toggle, "toggle", "Tap"),
        (Self::DoubleTap, "double-tap", "Double-tap"),
    ];

    pub(crate) fn label(self, lang: plugin_sdk::locale::Lang) -> &'static str {
        match self {
            Self::HoldOrDoubleTap => lang.pick(
                "Hold or double-tap",
                "Maintenir ou double appui",
                "Mantener o doble toque",
            ),
            Self::PushToTalk => lang.pick("Hold", "Maintenir", "Mantener"),
            Self::Toggle => lang.pick("Tap", "Appui", "Toque"),
            Self::DoubleTap => lang.pick("Double-tap", "Double appui", "Doble toque"),
        }
    }

    pub(crate) fn value(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(mode, ..)| *mode == self)
            .map_or("hold-or-double-tap", |(_, value, _)| value)
    }

    pub(crate) fn from_value(value: &str) -> Option<Self> {
        // Keep reading the pre-0.9 value as the new default mode.
        if value == "hold-or-toggle" {
            return Some(Self::HoldOrDoubleTap);
        }
        Self::ALL
            .iter()
            .find(|(_, known, _)| *known == value)
            .map(|(mode, ..)| *mode)
    }

    /// The shortest hold, in milliseconds, whose release stops recording.
    fn hold_threshold(self) -> i64 {
        match self {
            Self::HoldOrDoubleTap | Self::DoubleTap => HOLD_THRESHOLD_MS,
            Self::PushToTalk | Self::Toggle => 0,
        }
    }
}

/// The shortest hold, in milliseconds, that counts as hold-to-talk.
pub(crate) const HOLD_THRESHOLD_MS: i64 = 300;

/// The widest gap, in milliseconds, between a tap's release and the next
/// press for the pair to count as a double-tap.
pub(crate) const DOUBLE_TAP_WINDOW_MS: i64 = 350;

/// Presses closer together than this are one press, as from key repeat.
const DEBOUNCE_MS: i64 = 30;

/// What the plugin should do after a press, release or chord cancel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect {
    Start,
    Stop,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Idle,
    Recording,
    /// Stopped, and waiting for the text to paste.
    Processing,
}

/// The press that started the recording.
#[derive(Debug, Clone, Copy)]
struct Hold {
    pressed_at: i64,
    /// The recording outlives the key: the next press stops it.
    locked: bool,
    /// The key press that started this recording is still held down.
    key_down: bool,
}

/// A press that came while the last recording was being transcribed.
#[derive(Debug, Clone, Copy)]
struct Pending {
    pressed_at: i64,
    /// It starts a recording that outlives the key: a tap or double-tap.
    locked: bool,
}

/// The shortcut's state between events. Times are milliseconds on the
/// device's clock.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Activation {
    stage: Stage,
    hold: Option<Hold>,
    last_press: Option<i64>,
    pending: Option<Pending>,
    /// When the last short tap came up, to detect a double-tap.
    last_tap_up_at: Option<i64>,
    /// When an idle press began in `DoubleTap` mode.
    tap_started_at: Option<i64>,
}

impl Activation {
    pub(crate) const fn new() -> Self {
        Self {
            stage: Stage::Idle,
            hold: None,
            last_press: None,
            pending: None,
            last_tap_up_at: None,
            tap_started_at: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn is_recording(&self) -> bool {
        self.stage == Stage::Recording
    }

    /// Recording, or waiting for the text to paste.
    pub(crate) fn is_busy(&self) -> bool {
        self.stage != Stage::Idle
    }

    /// The recording goes on with the keys up.
    pub(crate) fn is_hands_free(&self) -> bool {
        self.stage == Stage::Recording && self.hold.is_some_and(|hold| hold.locked)
    }

    /// A press waits to start the next recording.
    pub(crate) fn next_waits(&self) -> bool {
        self.pending.is_some()
    }

    fn is_locked(&self) -> bool {
        self.hold.is_some_and(|hold| hold.locked) || self.pending.is_some_and(|press| press.locked)
    }

    fn within_double_tap(&self, now: i64) -> bool {
        self.last_tap_up_at
            .is_some_and(|up| now.saturating_sub(up) <= DOUBLE_TAP_WINDOW_MS)
    }

    /// The shortcut went down at `now`.
    pub(crate) fn press(&mut self, mode: Mode, now: i64) -> Option<Effect> {
        if self
            .last_press
            .is_some_and(|last| now.saturating_sub(last) < DEBOUNCE_MS)
        {
            return None;
        }
        self.last_press = Some(now);
        match self.stage {
            Stage::Processing => {
                match mode {
                    Mode::Toggle => {
                        if self.pending.is_some() {
                            self.pending = None;
                        } else {
                            self.pending = Some(Pending {
                                pressed_at: now,
                                locked: true,
                            });
                        }
                    }
                    Mode::DoubleTap => {
                        if self.pending.is_some() {
                            self.pending = None;
                            self.last_tap_up_at = None;
                            self.tap_started_at = None;
                        } else if self.within_double_tap(now) {
                            self.last_tap_up_at = None;
                            self.tap_started_at = None;
                            self.pending = Some(Pending {
                                pressed_at: now,
                                locked: true,
                            });
                        } else {
                            self.last_tap_up_at = None;
                            self.tap_started_at = Some(now);
                        }
                    }
                    Mode::HoldOrDoubleTap => {
                        if matches!(self.pending, Some(Pending { locked: true, .. })) {
                            self.pending = None;
                            self.last_tap_up_at = None;
                        } else if self.pending.is_none() {
                            let locked = self.within_double_tap(now);
                            self.last_tap_up_at = None;
                            self.pending = Some(Pending {
                                pressed_at: now,
                                locked,
                            });
                        }
                    }
                    Mode::PushToTalk => {
                        if matches!(self.pending, Some(Pending { locked: true, .. })) {
                            self.pending = None;
                        } else if self.pending.is_none() {
                            self.pending = Some(Pending {
                                pressed_at: now,
                                locked: false,
                            });
                        }
                    }
                }
                None
            }
            Stage::Idle => match mode {
                Mode::Toggle => {
                    self.last_tap_up_at = None;
                    self.tap_started_at = None;
                    Some(self.begin_recording(now, true))
                }
                Mode::PushToTalk => {
                    self.last_tap_up_at = None;
                    self.tap_started_at = None;
                    Some(self.begin_recording(now, false))
                }
                Mode::HoldOrDoubleTap => {
                    let locked = self.within_double_tap(now);
                    self.last_tap_up_at = None;
                    self.tap_started_at = None;
                    Some(self.begin_recording(now, locked))
                }
                Mode::DoubleTap => {
                    if self.within_double_tap(now) {
                        self.last_tap_up_at = None;
                        self.tap_started_at = None;
                        Some(self.begin_recording(now, true))
                    } else {
                        self.last_tap_up_at = None;
                        self.tap_started_at = Some(now);
                        None
                    }
                }
            },
            Stage::Recording => {
                // In toggle mode every press stops, even a recording that
                // began under a hold mode before you changed the setting.
                if self.is_locked() || mode == Mode::Toggle {
                    self.last_tap_up_at = None;
                    self.tap_started_at = None;
                    Some(self.begin_processing())
                } else {
                    // The key is still held: its release decides.
                    None
                }
            }
        }
    }

    /// The shortcut came up at `now`.
    pub(crate) fn release(&mut self, mode: Mode, now: i64) -> Option<Effect> {
        match self.stage {
            Stage::Recording => {
                if self.is_locked() || mode == Mode::Toggle {
                    if let Some(hold) = &mut self.hold {
                        hold.key_down = false;
                    }
                    return None;
                }
                let threshold = mode.hold_threshold();
                let held = self
                    .hold
                    .map_or(i64::MAX, |hold| now.saturating_sub(hold.pressed_at));
                if held >= threshold {
                    self.last_tap_up_at = None;
                    Some(self.begin_processing())
                } else {
                    // A single short tap cancels quietly and arms the double-tap window.
                    self.stage = Stage::Idle;
                    self.hold = None;
                    self.last_tap_up_at = Some(now);
                    Some(Effect::Cancel)
                }
            }
            Stage::Processing => {
                if mode == Mode::DoubleTap {
                    if let Some(started) = self.tap_started_at.take() {
                        if now.saturating_sub(started) < HOLD_THRESHOLD_MS {
                            self.last_tap_up_at = Some(now);
                        } else {
                            self.last_tap_up_at = None;
                        }
                    }
                    return None;
                }
                if let Some(pending) = self.pending
                    && !pending.locked
                    && mode != Mode::Toggle
                {
                    let held = now.saturating_sub(pending.pressed_at);
                    if mode == Mode::HoldOrDoubleTap {
                        if held < HOLD_THRESHOLD_MS {
                            self.last_tap_up_at = Some(now);
                        } else {
                            self.last_tap_up_at = None;
                        }
                        self.pending = None;
                    } else if held >= mode.hold_threshold() {
                        // A whole hold while busy has nothing left to say.
                        self.pending = None;
                    }
                }
                None
            }
            Stage::Idle => {
                if let Some(started) = self.tap_started_at.take() {
                    if now.saturating_sub(started) < HOLD_THRESHOLD_MS {
                        self.last_tap_up_at = Some(now);
                    } else {
                        self.last_tap_up_at = None;
                    }
                }
                None
            }
        }
    }

    /// Another key or modifier turned the current press into a chord (such
    /// as `⌥+e`). Cancels any recording started by this press and clears tap
    /// state so chorded typing never dictates or triggers a double-tap.
    pub(crate) fn chord_cancelled(&mut self) -> Option<Effect> {
        self.last_tap_up_at = None;
        self.tap_started_at = None;
        if self.stage == Stage::Recording && self.hold.is_some_and(|hold| hold.key_down) {
            self.stage = Stage::Idle;
            self.hold = None;
            return Some(Effect::Cancel);
        }
        if self.stage == Stage::Processing && self.pending.is_some_and(|pending| !pending.locked) {
            self.pending = None;
        }
        None
    }

    /// The recording couldn't start, as when no model is downloaded.
    pub(crate) fn start_failed(&mut self) {
        if self.stage == Stage::Recording {
            self.stage = Stage::Idle;
            self.hold = None;
            self.last_tap_up_at = None;
            self.tap_started_at = None;
        }
    }

    /// The text is pasted, or the recording ended without any. A press
    /// remembered meanwhile starts the next recording.
    pub(crate) fn finished(&mut self) -> Option<Effect> {
        self.stage = Stage::Idle;
        self.hold = None;
        let pending = self.pending.take()?;
        Some(self.begin_recording(pending.pressed_at, pending.locked))
    }

    /// You cancelled. Nothing waits to start either.
    pub(crate) fn cancelled(&mut self) {
        self.stage = Stage::Idle;
        self.hold = None;
        self.pending = None;
        self.last_tap_up_at = None;
        self.tap_started_at = None;
    }

    fn begin_recording(&mut self, pressed_at: i64, locked: bool) -> Effect {
        self.stage = Stage::Recording;
        self.hold = Some(Hold {
            pressed_at,
            locked,
            key_down: true,
        });
        Effect::Start
    }

    fn begin_processing(&mut self) -> Effect {
        self.stage = Stage::Processing;
        self.hold = None;
        Effect::Stop
    }
}

#[cfg(test)]
mod tests {
    use super::{Activation, DOUBLE_TAP_WINDOW_MS, Effect, HOLD_THRESHOLD_MS, Mode};

    #[test]
    fn hold_or_double_tap_stops_on_the_release_of_a_long_hold() {
        let mut state = Activation::new();
        assert_eq!(state.press(Mode::HoldOrDoubleTap, 0), Some(Effect::Start));
        assert_eq!(
            state.release(Mode::HoldOrDoubleTap, 1_000),
            Some(Effect::Stop)
        );
        assert!(state.is_busy());
        assert!(!state.is_recording());
    }

    #[test]
    fn hold_or_double_tap_cancels_a_single_short_tap_quietly() {
        let mut state = Activation::new();
        assert_eq!(state.press(Mode::HoldOrDoubleTap, 0), Some(Effect::Start));
        assert_eq!(
            state.release(Mode::HoldOrDoubleTap, 120),
            Some(Effect::Cancel)
        );
        assert!(!state.is_busy());
        assert!(!state.is_recording());
    }

    #[test]
    fn hold_or_double_tap_locks_hands_free_on_double_tap() {
        let mut state = Activation::new();
        assert_eq!(state.press(Mode::HoldOrDoubleTap, 0), Some(Effect::Start));
        assert_eq!(
            state.release(Mode::HoldOrDoubleTap, 100),
            Some(Effect::Cancel)
        );
        assert_eq!(state.press(Mode::HoldOrDoubleTap, 250), Some(Effect::Start));
        assert!(state.is_hands_free());
        assert_eq!(state.release(Mode::HoldOrDoubleTap, 340), None);
        assert!(state.is_recording());
        assert_eq!(
            state.press(Mode::HoldOrDoubleTap, 4_000),
            Some(Effect::Stop)
        );
        assert_eq!(state.release(Mode::HoldOrDoubleTap, 4_100), None);
    }

    #[test]
    fn hold_or_double_tap_ignores_second_tap_outside_window() {
        let mut state = Activation::new();
        assert_eq!(state.press(Mode::HoldOrDoubleTap, 0), Some(Effect::Start));
        assert_eq!(
            state.release(Mode::HoldOrDoubleTap, 100),
            Some(Effect::Cancel)
        );
        // Past the 350 ms window: starts unlocked, so a short release cancels again.
        let later = 100 + DOUBLE_TAP_WINDOW_MS + 1;
        assert_eq!(
            state.press(Mode::HoldOrDoubleTap, later),
            Some(Effect::Start)
        );
        assert!(!state.is_hands_free());
        assert_eq!(
            state.release(Mode::HoldOrDoubleTap, later + 100),
            Some(Effect::Cancel)
        );
    }

    #[test]
    fn the_hold_threshold_is_300_ms() {
        let mut held = Activation::new();
        held.press(Mode::HoldOrDoubleTap, 0);
        assert_eq!(
            held.release(Mode::HoldOrDoubleTap, HOLD_THRESHOLD_MS),
            Some(Effect::Stop)
        );
        let mut tapped = Activation::new();
        tapped.press(Mode::HoldOrDoubleTap, 0);
        assert_eq!(
            tapped.release(Mode::HoldOrDoubleTap, HOLD_THRESHOLD_MS - 1),
            Some(Effect::Cancel)
        );
        assert!(!tapped.is_recording());
    }

    #[test]
    fn a_press_while_the_key_is_held_does_nothing() {
        let mut state = Activation::new();
        state.press(Mode::HoldOrDoubleTap, 0);
        assert_eq!(state.press(Mode::HoldOrDoubleTap, 500), None);
        assert_eq!(
            state.release(Mode::HoldOrDoubleTap, 900),
            Some(Effect::Stop)
        );
    }

    #[test]
    fn push_to_talk_stops_on_every_release_even_a_short_one() {
        let mut state = Activation::new();
        assert_eq!(state.press(Mode::PushToTalk, 0), Some(Effect::Start));
        assert_eq!(state.release(Mode::PushToTalk, 50), Some(Effect::Stop));
    }

    #[test]
    fn toggle_ignores_releases_and_stops_on_the_next_press() {
        let mut state = Activation::new();
        assert_eq!(state.press(Mode::Toggle, 0), Some(Effect::Start));
        assert_eq!(state.release(Mode::Toggle, 2_000), None);
        assert!(state.is_recording());
        assert_eq!(state.press(Mode::Toggle, 5_000), Some(Effect::Stop));
    }

    #[test]
    fn double_tap_ignores_single_tap_and_single_hold_and_locks_on_two_taps() {
        let mut state = Activation::new();
        assert_eq!(state.press(Mode::DoubleTap, 0), None);
        assert_eq!(state.release(Mode::DoubleTap, 100), None);
        assert!(!state.is_busy());
        // Second tap within 350 ms starts locked hands-free.
        assert_eq!(
            state.press(Mode::DoubleTap, 100 + DOUBLE_TAP_WINDOW_MS),
            Some(Effect::Start)
        );
        assert!(state.is_hands_free());
        assert_eq!(state.release(Mode::DoubleTap, 550), None);
        assert_eq!(state.press(Mode::DoubleTap, 3_000), Some(Effect::Stop));
        assert_eq!(state.finished(), None);

        // A long hold does not arm double-tap.
        assert_eq!(state.press(Mode::DoubleTap, 5_000), None);
        assert_eq!(state.release(Mode::DoubleTap, 5_400), None);
        assert_eq!(state.press(Mode::DoubleTap, 5_500), None);
        assert!(!state.is_busy());
    }

    #[test]
    fn chord_cancellation_aborts_active_press_and_clears_double_tap_window() {
        // HoldOrDoubleTap mid-hold chord.
        let mut state = Activation::new();
        assert_eq!(state.press(Mode::HoldOrDoubleTap, 0), Some(Effect::Start));
        assert_eq!(state.chord_cancelled(), Some(Effect::Cancel));
        assert!(!state.is_busy());
        // Subsequent release or quick tap does not trigger double-tap.
        assert_eq!(state.release(Mode::HoldOrDoubleTap, 80), None);
        assert_eq!(state.press(Mode::HoldOrDoubleTap, 200), Some(Effect::Start));
        assert!(!state.is_hands_free());

        // Chord right after a single tap clears the pending tap window.
        let mut tapped = Activation::new();
        assert_eq!(tapped.press(Mode::HoldOrDoubleTap, 0), Some(Effect::Start));
        assert_eq!(
            tapped.release(Mode::HoldOrDoubleTap, 90),
            Some(Effect::Cancel)
        );
        assert_eq!(tapped.chord_cancelled(), None);
        assert_eq!(
            tapped.press(Mode::HoldOrDoubleTap, 200),
            Some(Effect::Start)
        );
        assert!(!tapped.is_hands_free());

        // Chord on the press that started a Toggle recording cancels it.
        let mut toggle = Activation::new();
        assert_eq!(toggle.press(Mode::Toggle, 0), Some(Effect::Start));
        assert_eq!(toggle.chord_cancelled(), Some(Effect::Cancel));
        assert!(!toggle.is_busy());

        // Once Toggle is hands-free (key released), a later chord leaves it alone.
        assert_eq!(toggle.press(Mode::Toggle, 500), Some(Effect::Start));
        assert_eq!(toggle.release(Mode::Toggle, 600), None);
        assert_eq!(toggle.chord_cancelled(), None);
        assert!(toggle.is_recording());

        // Chord in DoubleTap cancels tap-1 window and cancels tap-2 while held.
        let mut dbl = Activation::new();
        assert_eq!(dbl.press(Mode::DoubleTap, 0), None);
        assert_eq!(dbl.release(Mode::DoubleTap, 90), None);
        assert_eq!(dbl.chord_cancelled(), None);
        assert_eq!(dbl.press(Mode::DoubleTap, 200), None);
        assert!(!dbl.is_busy());

        assert_eq!(dbl.release(Mode::DoubleTap, 280), None);
        assert_eq!(dbl.press(Mode::DoubleTap, 400), Some(Effect::Start));
        assert_eq!(dbl.chord_cancelled(), Some(Effect::Cancel));
        assert!(!dbl.is_busy());
    }

    #[test]
    fn a_toggle_press_stops_a_recording_that_started_as_a_hold() {
        let mut state = Activation::new();
        state.press(Mode::HoldOrDoubleTap, 0);
        assert_eq!(state.press(Mode::Toggle, 1_000), Some(Effect::Stop));
    }

    #[test]
    fn presses_inside_the_debounce_window_are_one_press() {
        let mut state = Activation::new();
        assert_eq!(state.press(Mode::Toggle, 0), Some(Effect::Start));
        assert_eq!(state.press(Mode::Toggle, 10), None);
        assert!(state.is_recording());
    }

    #[test]
    fn a_press_while_busy_starts_the_next_recording_once_the_text_is_pasted() {
        let mut state = Activation::new();
        state.press(Mode::Toggle, 0);
        state.press(Mode::Toggle, 1_000);
        assert_eq!(state.press(Mode::Toggle, 1_500), None);
        assert_eq!(state.finished(), Some(Effect::Start));
        assert!(state.is_recording());
        // It started locked, as a toggle press does.
        assert_eq!(state.release(Mode::Toggle, 1_600), None);
    }

    #[test]
    fn two_toggle_presses_while_busy_net_to_nothing() {
        let mut state = Activation::new();
        state.press(Mode::Toggle, 0);
        state.press(Mode::Toggle, 1_000);
        state.press(Mode::Toggle, 1_500);
        state.press(Mode::Toggle, 1_800);
        assert_eq!(state.finished(), None);
        assert!(!state.is_busy());
    }

    #[test]
    fn hold_or_double_tap_while_busy_queues_only_on_double_tap_or_hold() {
        // Single short tap while busy does not queue.
        let mut tapped = Activation::new();
        tapped.press(Mode::HoldOrDoubleTap, 0);
        tapped.release(Mode::HoldOrDoubleTap, 1_000);
        tapped.press(Mode::HoldOrDoubleTap, 1_200);
        tapped.release(Mode::HoldOrDoubleTap, 1_300);
        assert_eq!(tapped.finished(), None);

        // Double-tap while busy queues a locked recording.
        let mut double = Activation::new();
        double.press(Mode::HoldOrDoubleTap, 0);
        double.release(Mode::HoldOrDoubleTap, 1_000);
        double.press(Mode::HoldOrDoubleTap, 1_200);
        double.release(Mode::HoldOrDoubleTap, 1_300);
        double.press(Mode::HoldOrDoubleTap, 1_450);
        double.release(Mode::HoldOrDoubleTap, 1_520);
        assert_eq!(double.finished(), Some(Effect::Start));
        assert_eq!(double.release(Mode::HoldOrDoubleTap, 1_600), None);
        assert_eq!(
            double.press(Mode::HoldOrDoubleTap, 3_000),
            Some(Effect::Stop)
        );
    }

    #[test]
    fn hold_or_double_tap_a_whole_hold_while_busy_nets_to_nothing() {
        let mut state = Activation::new();
        state.press(Mode::HoldOrDoubleTap, 0);
        state.release(Mode::HoldOrDoubleTap, 1_000);
        state.press(Mode::HoldOrDoubleTap, 1_200);
        state.release(Mode::HoldOrDoubleTap, 2_000);
        assert_eq!(state.finished(), None);
    }

    #[test]
    fn a_held_key_while_busy_starts_recording_unlocked_when_the_text_is_pasted() {
        let mut state = Activation::new();
        state.press(Mode::HoldOrDoubleTap, 0);
        state.release(Mode::HoldOrDoubleTap, 1_000);
        state.press(Mode::HoldOrDoubleTap, 1_200);
        assert_eq!(state.finished(), Some(Effect::Start));
        // The hold counts from the real key-down.
        assert_eq!(
            state.release(Mode::HoldOrDoubleTap, 1_600),
            Some(Effect::Stop)
        );
    }

    #[test]
    fn a_failed_start_goes_back_to_idle() {
        let mut state = Activation::new();
        state.press(Mode::Toggle, 0);
        state.start_failed();
        assert!(!state.is_busy());
        assert_eq!(state.press(Mode::Toggle, 1_000), Some(Effect::Start));
    }

    #[test]
    fn cancelling_drops_a_remembered_press_and_tap_window() {
        let mut state = Activation::new();
        state.press(Mode::Toggle, 0);
        state.press(Mode::Toggle, 1_000);
        state.press(Mode::Toggle, 1_500);
        state.cancelled();
        assert_eq!(state.finished(), None);

        state.press(Mode::HoldOrDoubleTap, 2_000);
        state.release(Mode::HoldOrDoubleTap, 2_080);
        state.cancelled();
        state.press(Mode::HoldOrDoubleTap, 2_200);
        assert!(!state.is_hands_free());
    }

    #[test]
    fn modes_read_back_from_their_values_including_legacy_default() {
        for (mode, value, _) in Mode::ALL {
            assert_eq!(Mode::from_value(value), Some(mode));
            assert_eq!(mode.value(), value);
        }
        assert_eq!(
            Mode::from_value("hold-or-toggle"),
            Some(Mode::HoldOrDoubleTap)
        );
        assert_eq!(Mode::from_value("sometimes"), None);
        assert_eq!(Mode::default(), Mode::HoldOrDoubleTap);
    }
}

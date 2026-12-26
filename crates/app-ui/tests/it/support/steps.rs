//! The steps a UI test takes between its checks: running frames until the
//! window settles, waiting for something to show, and pressing keys.

use std::time::{Duration, Instant};

use egui::{Key, Modifiers};
use egui_kittest::Harness;

use super::tree;

/// A harness state that says whether the window it draws waits for
/// background work, such as a plugin's answer.
pub trait Busy {
    fn busy(&self) -> bool;
}

impl Busy for app_ui::NouraUi {
    fn busy(&self) -> bool {
        self.is_busy()
    }
}

/// How long a test waits for background work or for something to show.
fn patience() -> Duration {
    app_core::patience(Duration::from_secs(120))
}

/// Run frames until the app finishes background work and the window stops
/// asking for more. The spinner keeps repainting while work runs, so this
/// steps one frame at a time until the work ends, and plugins answer on
/// their own threads, so it waits in real time for them.
#[track_caller]
pub fn settle<S: Busy>(harness: &mut Harness<'static, S>) {
    let deadline = Instant::now() + patience();
    // A folder dialog that opens in the first frame answers in the next.
    harness.step();
    loop {
        harness.step();
        if !harness.state().busy() {
            harness.run();
            // A frame may have started more work, such as a plugin's
            // answer asking for another.
            if !harness.state().busy() {
                return;
            }
        }
        assert!(Instant::now() < deadline, "background work never finished");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Run frames until the app finishes background work, then a few more,
/// without waiting for the window to stop asking for frames. A picture of
/// a window that keeps repainting, such as one showing a page's spinner
/// or a PDF search field's caret, waits with this.
#[track_caller]
pub fn idle<S: Busy>(harness: &mut Harness<'static, S>) {
    let deadline = Instant::now() + patience();
    loop {
        harness.step();
        if !harness.state().busy() {
            break;
        }
        assert!(Instant::now() < deadline, "background work never finished");
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run_steps(6);
}

/// Step frames, waiting in real time, until `done` holds, and leave the
/// window as it is then. A test that checks a passing state, such as a
/// spinner, waits with this.
#[track_caller]
pub fn step_until<S>(
    harness: &mut Harness<'static, S>,
    mut done: impl FnMut(&Harness<'static, S>) -> bool,
) {
    // Longer than the rescan that finds what the watcher missed.
    let deadline = Instant::now() + patience();
    while !done(harness) {
        assert!(
            Instant::now() < deadline,
            "the window never got there; it shows:\n{}",
            tree(harness)
        );
        std::thread::sleep(Duration::from_millis(10));
        harness.step();
    }
}

/// Step frames until `done` holds, then [`settle`].
#[track_caller]
pub fn wait_until<S: Busy>(
    harness: &mut Harness<'static, S>,
    done: impl FnMut(&Harness<'static, S>) -> bool,
) {
    step_until(harness, done);
    settle(harness);
}

/// Press `key`, then [`settle`].
#[track_caller]
pub fn press<S: Busy>(harness: &mut Harness<'static, S>, key: Key) {
    harness.key_press(key);
    settle(harness);
}

/// Press `key` with `modifiers` held, then [`settle`].
#[track_caller]
pub fn press_with<S: Busy>(harness: &mut Harness<'static, S>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    settle(harness);
}

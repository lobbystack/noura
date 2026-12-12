//! Blinking caret.

use egui::{Color32, Rangef, Rect, Ui, pos2};

const WIDTH: f32 = 2.0;

/// How long the caret shows, then hides, in each blink. Two states, so a
/// blink wakes the window twice a second and draws from the layout it
/// already made.
const ON: f32 = 0.5;
const OFF: f32 = 0.5;
const PERIOD: f32 = ON + OFF;

pub fn paint_caret(ui: &Ui, x: f32, y: Rangef, color: Color32) {
    let rect = Rect::from_min_max(pos2(x - WIDTH * 0.5, y.min), pos2(x + WIDTH * 0.5, y.max));
    ui.painter().rect_filled(rect, WIDTH * 0.5, color);
}

pub fn with_blinking_caret(ui: &Ui, time_since_interact: f64, paint: impl FnOnce(f32)) {
    let t = (time_since_interact as f32).rem_euclid(PERIOD);
    let delay = if t < ON {
        paint(1.0);
        ON - t
    } else {
        PERIOD - t
    };
    ui.ctx().request_repaint_after_secs(delay);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The caret shows for `ON`, hides for `OFF`, and asks for a frame
    /// only when it changes.
    #[test]
    fn the_caret_blinks_in_two_states() {
        let ctx = egui::Context::default();
        let mut seen = Vec::new();
        for time in [0.0, 0.2, 0.6, 0.9, 1.1] {
            crate::tests::run_frame(&ctx, egui::RawInput::default(), |ui| {
                with_blinking_caret(ui, time, |alpha| seen.push((time, alpha)));
            });
        }
        assert_eq!(seen, [(0.0, 1.0), (0.2, 1.0), (1.1, 1.0)]);
    }
}

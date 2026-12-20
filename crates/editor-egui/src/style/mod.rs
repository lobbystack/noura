//! Shared editor styling helpers: display tracking and the overlay scrollbar.

pub mod overlay_scroll;

/// Tracking, in em, for text `points` high. Body sizes keep the font's own
/// spacing; display sizes tighten as they grow, since letters drawn large
/// read too far apart.
pub fn tracking(points: f32) -> f32 {
    if points < 18.0 {
        0.0
    } else {
        -0.0223 + 0.185 * (-0.1745 * points).exp()
    }
}

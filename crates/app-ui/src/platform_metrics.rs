//! The operating systems' own measurements of the window controls Noura
//! places or draws. They come from each platform's toolkit rather than
//! from Noura's spacing scale, so they may fall off it. Each names its
//! source.

/// AppKit's close, minimize and zoom buttons, as `standardWindowButton`
/// frames place them in a standard window on macOS 15 and macOS 26: the
/// first button's center from the window's left edge, the distance
/// between two buttons' centers, and the circle each draws.
pub const MAC_WINDOW_BUTTON_FIRST_CENTER: f32 = 14.0;
pub const MAC_WINDOW_BUTTON_PITCH: f32 = 20.0;
pub const MAC_WINDOW_BUTTON_CIRCLE: f32 = 12.0;

/// Where AppKit's zoom button, the last of the three, ends, from the
/// window's left edge: 60 points.
pub const MAC_WINDOW_BUTTONS_END: f32 =
    MAC_WINDOW_BUTTON_FIRST_CENTER + 2.0 * MAC_WINDOW_BUTTON_PITCH + MAC_WINDOW_BUTTON_CIRCLE / 2.0;

/// libadwaita's header bar buttons, which Noura draws on Linux: a
/// 24-point circle in a 34-point target, 3 points between two buttons and
/// 7 from the window's edge.
pub const ADWAITA_BUTTON: f32 = 34.0;
pub const ADWAITA_CIRCLE: f32 = 24.0;
pub const ADWAITA_BUTTON_SPACING: f32 = 3.0;
pub const ADWAITA_EDGE: f32 = 7.0;

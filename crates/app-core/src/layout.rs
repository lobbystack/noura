//! The window layout this device remembers for every workspace: whether
//! the sidebar shows, its width and the sidebar sections you folded.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::store::JsonStore;

/// The sidebar's narrowest width in points, and its width until you
/// resize it.
pub const SIDEBAR_MIN_WIDTH: f32 = 224.0;

/// The sidebar's widest width in points.
pub const SIDEBAR_MAX_WIDTH: f32 = 480.0;

/// The right side panel's narrowest width in points.
pub const SIDE_PANEL_MIN_WIDTH: f32 = 280.0;

/// The right side panel's default width in points until you resize it.
pub const SIDE_PANEL_DEFAULT_WIDTH: f32 = 420.0;

/// The right side panel's widest width in points.
pub const SIDE_PANEL_MAX_WIDTH: f32 = 720.0;

/// Default, minimum, and maximum inner window sizes in logical points.
pub const WINDOW_DEFAULT_SIZE: [f32; 2] = [1100.0, 720.0];
pub const WINDOW_MIN_SIZE: [f32; 2] = [640.0, 420.0];
pub const WINDOW_MAX_SIZE: [f32; 2] = [16384.0, 16384.0];

/// The key of the sidebar section that holds the file tree.
pub const FILES_SECTION: &str = "files";

/// The layout this device remembers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    /// False once you hide the sidebar.
    pub sidebar_shown: bool,
    /// The sidebar's width in points, from [`SIDEBAR_MIN_WIDTH`] to
    /// [`SIDEBAR_MAX_WIDTH`].
    pub sidebar_width: f32,
    /// The sidebar sections you folded, by section key.
    pub collapsed_sections: Vec<String>,
    /// True while the right side panel is open. Each window's saved view
    /// remembers it with the panel's tabs, not this file.
    #[serde(skip)]
    pub side_panel_shown: bool,
    /// The right side panel's width in points, from [`SIDE_PANEL_MIN_WIDTH`]
    /// to [`SIDE_PANEL_MAX_WIDTH`].
    pub side_panel_width: f32,
    /// The remembered inner window size `[width, height]` in logical points,
    /// clamped to [`WINDOW_MIN_SIZE`]..=[`WINDOW_MAX_SIZE`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_size: Option<[f32; 2]>,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            sidebar_shown: true,
            sidebar_width: SIDEBAR_MIN_WIDTH,
            collapsed_sections: Vec::new(),
            side_panel_shown: false,
            side_panel_width: SIDE_PANEL_DEFAULT_WIDTH,
            window_size: None,
        }
    }
}

/// Reads and writes `layout.json` in the app data folder.
pub(crate) struct LayoutStore {
    store: JsonStore<Layout>,
}

impl LayoutStore {
    pub(crate) fn new(app_data: &Path) -> Self {
        Self {
            store: JsonStore::new(app_data.join("layout.json"), "window layout"),
        }
    }

    /// The saved layout, or the default one when there is none or Noura
    /// can't read it. A width out of range comes back as the nearest
    /// width in range.
    pub(crate) fn load(&self) -> Layout {
        let mut layout = self.store.load();
        layout.sidebar_width = sidebar_width(layout.sidebar_width).unwrap_or(SIDEBAR_MIN_WIDTH);
        layout.side_panel_width =
            side_panel_width(layout.side_panel_width).unwrap_or(SIDE_PANEL_DEFAULT_WIDTH);
        layout.window_size = layout
            .window_size
            .and_then(|[width, height]| clamped_window_size(width, height));
        layout
    }

    /// Save the layout. A failure goes to the log: the layout still
    /// applies until Noura quits.
    pub(crate) fn save(&self, layout: &Layout) {
        if let Err(error) = self.store.save(layout) {
            tracing::warn!(%error, "the window layout could not be saved");
        }
    }
}

/// `width` rounded to whole points and kept from the minimum to the
/// maximum, or `None` when it isn't a number.
pub(crate) fn sidebar_width(width: f32) -> Option<f32> {
    width
        .is_finite()
        .then(|| width.round().clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH))
}

/// `width` rounded to whole points and clamped to the right side panel's
/// range, or `None` when it isn't a number.
pub(crate) fn side_panel_width(width: f32) -> Option<f32> {
    width.is_finite().then(|| {
        width
            .round()
            .clamp(SIDE_PANEL_MIN_WIDTH, SIDE_PANEL_MAX_WIDTH)
    })
}

/// `[width, height]` rounded to whole points and clamped to
/// [`WINDOW_MIN_SIZE`]..=[`WINDOW_MAX_SIZE`], or `None` when either side is
/// non-finite or non-positive.
pub fn clamped_window_size(width: f32, height: f32) -> Option<[f32; 2]> {
    (width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0).then(|| {
        [
            width.round().clamp(WINDOW_MIN_SIZE[0], WINDOW_MAX_SIZE[0]),
            height.round().clamp(WINDOW_MIN_SIZE[1], WINDOW_MAX_SIZE[1]),
        ]
    })
}

/// The window size remembered in `app_data/layout.json`, clamped to valid
/// bounds, or `None` when none was saved or the saved value is unusable.
pub fn saved_window_size(app_data: &Path) -> Option<[f32; 2]> {
    LayoutStore::new(app_data).load().window_size
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamped_window_size_validates_and_clamps_bounds() {
        assert_eq!(clamped_window_size(1280.4, 820.6), Some([1280.0, 821.0]));
        assert_eq!(clamped_window_size(200.0, 100.0), Some(WINDOW_MIN_SIZE));
        assert_eq!(
            clamped_window_size(99_999.0, 50_000.0),
            Some(WINDOW_MAX_SIZE)
        );
        assert_eq!(clamped_window_size(0.0, 720.0), None);
        assert_eq!(clamped_window_size(-800.0, 720.0), None);
        assert_eq!(clamped_window_size(f32::NAN, 720.0), None);
        assert_eq!(clamped_window_size(1100.0, f32::INFINITY), None);
    }

    #[test]
    fn layout_store_round_trips_and_sanitizes_window_size() {
        let dir = tempfile::tempdir().unwrap();
        let store = LayoutStore::new(dir.path());
        assert_eq!(saved_window_size(dir.path()), None);

        let layout = Layout {
            window_size: Some([1440.0, 900.0]),
            ..Layout::default()
        };
        store.save(&layout);
        assert_eq!(saved_window_size(dir.path()), Some([1440.0, 900.0]));

        // Values below minimum clamp up on load.
        std::fs::write(
            dir.path().join("layout.json"),
            r#"{"windowSize":[300,200]}"#,
        )
        .unwrap();
        assert_eq!(saved_window_size(dir.path()), Some(WINDOW_MIN_SIZE));

        // Negative or zero sizes fall back to None (default size).
        std::fs::write(
            dir.path().join("layout.json"),
            r#"{"windowSize":[-10,700]}"#,
        )
        .unwrap();
        assert_eq!(saved_window_size(dir.path()), None);

        // Corrupt JSON falls back cleanly without failing.
        std::fs::write(dir.path().join("layout.json"), "{not json").unwrap();
        assert_eq!(saved_window_size(dir.path()), None);
    }
}

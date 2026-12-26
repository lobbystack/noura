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
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            sidebar_shown: true,
            sidebar_width: SIDEBAR_MIN_WIDTH,
            collapsed_sections: Vec::new(),
            side_panel_shown: false,
            side_panel_width: SIDE_PANEL_DEFAULT_WIDTH,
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

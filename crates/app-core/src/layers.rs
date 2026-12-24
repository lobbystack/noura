//! What covers the window, or a part of it, in the order Escape closes
//! it. [`crate::App::layers`] lists what shows now, top first, and
//! [`crate::App::escape`] closes or cancels the top one.

use crate::{Overlay, TabId};

/// Something that shows over the window, or over a part of it, and that
/// Escape closes or cancels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// A file tree row on the move. Escape drops it where it started, as
    /// it does a tab's or a page's drag.
    TreeDrag,
    /// The prompt after a note couldn't save. Escape keeps editing.
    UnsavedPrompt,
    /// The share dialog. Escape closes it.
    Share,
    /// The prompt that asks whether the model may run a tool call. Escape
    /// denies it.
    ToolPrompt,
    /// The sheet that asks whether an Orb that waits for review may run.
    /// Escape keeps it paused.
    OrbReview,
    /// The plugin install dialog. Escape installs nothing.
    PluginInstall,
    /// The dialog that makes a new workspace, over the open one. Escape
    /// goes one step back, or closes it.
    NewWorkspace,
    /// Search. Escape closes it.
    Palette,
    /// Settings. Escape closes it.
    Settings,
    /// The question before a folder goes to the trash. Escape keeps the
    /// folder.
    Trash,
    /// The conflict review of the note in this tab. Escape takes back a
    /// version you chose, or else keeps editing.
    ConflictReview(TabId),
    /// A row of the file tree being renamed or named in place. Escape
    /// keeps its old name.
    Rename,
}

impl Layer {
    /// The overlay this layer is for keys and menu items, which don't
    /// reach past it. A drag and a rename cover nothing.
    pub fn overlay(self) -> Option<Overlay> {
        match self {
            Self::UnsavedPrompt
            | Self::Share
            | Self::ToolPrompt
            | Self::OrbReview
            | Self::PluginInstall
            | Self::NewWorkspace
            | Self::Trash
            | Self::ConflictReview(_) => Some(Overlay::Dialog),
            Self::Palette => Some(Overlay::Palette),
            Self::Settings => Some(Overlay::Settings),
            Self::TreeDrag | Self::Rename => None,
        }
    }
}

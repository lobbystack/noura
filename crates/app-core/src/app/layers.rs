//! What covers the window, top first, and Escape, which closes or
//! cancels the top of it.

use super::App;
use crate::{Layer, Tab, TabId, shares::ShareAction};

impl App {
    /// What covers the window now, or a part of it, top first. A drag
    /// in progress comes first. The dialogs that ask something come
    /// before search, search before Settings, and Settings before the
    /// dialogs a file or a note asks from under it. A rename in the file
    /// tree is under everything.
    pub fn layers(&self) -> Vec<Layer> {
        let mut layers = Vec::new();
        if self.tree().is_some_and(|tree| tree.dragging().is_some()) {
            layers.push(Layer::TreeDrag);
        }
        if self.unsaved_prompt().is_some() {
            layers.push(Layer::UnsavedPrompt);
        }
        if self.share_screen().open {
            layers.push(Layer::Share);
        }
        if self.approval_sheet().is_some() {
            layers.push(Layer::ToolPrompt);
        }
        if self.orb_review().is_some() {
            layers.push(Layer::OrbReview);
        }
        if self.plugin_install.is_some() {
            layers.push(Layer::PluginInstall);
        }
        if self.workspace.is_some() && self.onboarding().is_some() {
            layers.push(Layer::NewWorkspace);
        }
        if self.palette.is_some() {
            layers.push(Layer::Palette);
        }
        if self.settings.is_some() {
            layers.push(Layer::Settings);
        }
        if self.pending_trash.is_some() {
            layers.push(Layer::Trash);
        }
        if let Some(tab) = self.conflict_under_review() {
            layers.push(Layer::ConflictReview(tab));
        }
        if self.renaming.is_some() {
            layers.push(Layer::Rename);
        }
        layers
    }

    /// Escape: close or cancel the top of [`App::layers`], as its own
    /// Close, Cancel or Keep editing would. Returns the layer it closed,
    /// or `None` when nothing covers the window and the key is the
    /// focused area's.
    pub fn escape(&mut self) -> Option<Layer> {
        let layer = self.layers().into_iter().next()?;
        match layer {
            Layer::TreeDrag => self.cancel_tree_drag(),
            Layer::UnsavedPrompt => self.keep_editing(),
            Layer::Share => self.share_action(ShareAction::Close),
            Layer::ToolPrompt => {
                if let Some(prompt) = self.approval_sheet() {
                    self.answer_ai_tool(&prompt, false);
                }
            }
            Layer::OrbReview => {
                if let Some(review) = self.orb_review() {
                    let _ = self.answer_orb_review(&review.orb_id, false);
                }
            }
            Layer::PluginInstall => self.cancel_plugin_install(),
            Layer::NewWorkspace => self.back_in_onboarding(),
            Layer::Palette => self.close_palette(),
            Layer::Settings => self.close_settings(),
            Layer::Trash => self.cancel_trash(),
            Layer::ConflictReview(tab) => {
                let confirming = self
                    .note(tab)
                    .and_then(|note| note.conflict())
                    .is_some_and(|conflict| conflict.confirming().is_some());
                if confirming {
                    self.cancel_version_choice(tab);
                } else {
                    self.close_conflict_review(tab);
                }
            }
            Layer::Rename => self.cancel_rename(),
        }
        Some(layer)
    }

    /// The tab whose note shows its conflict review: the active tab, or
    /// the side panel's while it shows.
    fn conflict_under_review(&self) -> Option<TabId> {
        let side = self
            .layout
            .side_panel_shown
            .then(|| self.side_tabs.active())
            .flatten();
        [self.tabs.active(), side]
            .into_iter()
            .flatten()
            .map(Tab::id)
            .find(|tab| {
                self.note(*tab)
                    .and_then(|note| note.conflict())
                    .is_some_and(|conflict| conflict.is_reviewing())
            })
    }
}

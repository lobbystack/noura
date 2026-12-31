//! Appearance, text size, line width, zoom and spell check. Each change
//! applies at once and is saved for this device.

use super::{App, Change};
use crate::{
    Appearance, EditorFont, LanguageChoice, LineWidth, Preferences, TextSize, i18n::Lang,
    preferences::ACTUAL_SIZE,
};

impl App {
    /// This device's appearance, text size, line width, zoom and spell
    /// check.
    pub fn preferences(&self) -> &Preferences {
        &self.preferences
    }

    pub fn set_appearance(&mut self, appearance: Appearance) {
        self.change_preferences(|preferences| preferences.appearance = appearance);
    }

    /// Set the body typeface used in the note editor.
    pub fn set_editor_font(&mut self, font: EditorFont) {
        self.change_preferences(|preferences| preferences.editor_font = font);
    }

    /// Set the size of document text.
    pub fn set_text_size(&mut self, text_size: TextSize) {
        self.change_preferences(|preferences| preferences.text_size = text_size);
    }

    /// Use `width` for every open note from now on.
    pub fn set_line_width(&mut self, line_width: LineWidth) {
        self.change_preferences(|preferences| preferences.line_width = line_width);
    }

    /// Mark misspelled words in every open note, or stop.
    pub fn set_spell_check(&mut self, on: bool) {
        self.change_preferences(|preferences| preferences.spell_check = on);
    }

    /// Show the file tree under every page's own sidebar, or only on the
    /// Files page.
    pub fn set_files_in_every_sidebar(&mut self, on: bool) {
        self.change_preferences(|preferences| preferences.files_in_every_sidebar = on);
    }

    /// Show `.md` extensions on Markdown files in the sidebar.
    pub fn set_show_file_extensions(&mut self, show: bool) {
        self.change_preferences(|preferences| preferences.show_file_extensions = show);
    }

    /// The display language chosen on this device.
    pub fn language_choice(&self) -> LanguageChoice {
        self.preferences.language
    }

    /// Change this device's display language, save it to `preferences.json`,
    /// and refresh running plugins and observers.
    pub fn set_language(&mut self, choice: LanguageChoice) {
        self.change_preferences(|preferences| preferences.language = choice);
    }

    /// The active BCP 47 locale tag: the explicit language code when chosen,
    /// otherwise the system locale falling back to `"en-US"`.
    pub fn effective_locale(&self) -> String {
        crate::i18n::effective_locale(self.preferences.language, self.system.locale().as_deref())
    }

    /// The active display language derived from [`Self::effective_locale`].
    pub fn lang(&self) -> Lang {
        Lang::from_tag(&self.effective_locale())
    }

    /// Zoom in one level, up to 200%.
    pub fn zoom_in(&mut self) {
        let zoom = self.preferences.zoom_step(1);
        self.change_preferences(|preferences| preferences.zoom = zoom);
    }

    /// Zoom out one level, down to 50%.
    pub fn zoom_out(&mut self) {
        let zoom = self.preferences.zoom_step(-1);
        self.change_preferences(|preferences| preferences.zoom = zoom);
    }

    /// Zoom back to 100%.
    pub fn actual_size(&mut self) {
        self.change_preferences(|preferences| preferences.zoom = ACTUAL_SIZE);
    }

    fn change_preferences(&mut self, change: impl FnOnce(&mut Preferences)) {
        let before = self.preferences;
        change(&mut self.preferences);
        if self.preferences != before {
            let language_changed = self.preferences.language != before.language;
            self.preferences_store.save(&self.preferences);
            self.listeners.emit(Change::Preferences);
            // Every window draws with the same preferences.
            self.preferences_seen = self.session.set_preferences(self.key, self.preferences);
            if language_changed {
                self.retranslate_notices();
                *self
                    .tray_menu
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                self.poll_plugins();
            }
        }
    }
}

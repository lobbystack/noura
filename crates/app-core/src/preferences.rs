//! Appearance, text size, line width, zoom and spell check: choices that
//! stay on this device, kept in `preferences.json` in the app data folder and never in
//! a workspace.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::store::JsonStore;

/// Whether Noura draws light or dark.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Appearance {
    Light,
    Dark,
    /// Follow the system's appearance, including changes while Noura runs.
    #[default]
    MatchSystem,
}

impl Appearance {
    /// Every choice, in the order Settings offers them.
    pub const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::MatchSystem];

    pub fn title(self) -> &'static str {
        self.title_in(crate::i18n::Lang::En)
    }

    pub fn title_in(self, lang: crate::i18n::Lang) -> &'static str {
        match self {
            Self::Light => lang.pick("Light", "Clair", "Claro"),
            Self::Dark => lang.pick("Dark", "Sombre", "Oscuro"),
            Self::MatchSystem => lang.pick("Match system", "Système", "Según el sistema"),
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::MatchSystem => "system",
        }
    }
}

/// The size of document text, such as a note's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum TextSize {
    Small,
    #[default]
    Default,
    Large,
}

impl TextSize {
    /// Every size, in the order Settings offers them.
    pub const ALL: [Self; 3] = [Self::Small, Self::Default, Self::Large];

    pub fn title(self) -> &'static str {
        self.title_in(crate::i18n::Lang::En)
    }

    pub fn title_in(self, lang: crate::i18n::Lang) -> &'static str {
        match self {
            Self::Small => lang.pick("Small", "Petite", "Pequeño"),
            Self::Default => lang.pick("Default", "Par défaut", "Normal"),
            Self::Large => lang.pick("Large", "Grande", "Grande"),
        }
    }

    /// The document font size in points at 100% zoom, as the legacy app
    /// sized it: 15, 16 or 18.
    pub fn points(self) -> f32 {
        match self {
            Self::Small => 15.0,
            Self::Default => 16.0,
            Self::Large => 18.0,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Default => "default",
            Self::Large => "large",
        }
    }
}

/// How wide a note's lines run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum LineWidth {
    Narrow,
    #[default]
    Default,
    /// The whole width of the window.
    Full,
}

impl LineWidth {
    /// Every width, in the order Settings offers them.
    pub const ALL: [Self; 3] = [Self::Narrow, Self::Default, Self::Full];

    pub fn title(self) -> &'static str {
        self.title_in(crate::i18n::Lang::En)
    }

    pub fn title_in(self, lang: crate::i18n::Lang) -> &'static str {
        match self {
            Self::Narrow => lang.pick("Narrow", "Étroite", "Estrecho"),
            Self::Default => lang.pick("Default", "Par défaut", "Normal"),
            Self::Full => lang.pick("Full width", "Pleine largeur", "Ancho completo"),
        }
    }

    /// The widest a note's text runs, in points, as the legacy app sized it
    /// (40rem and 48rem), or `None` for the whole width.
    pub fn points(self) -> Option<f32> {
        match self {
            Self::Narrow => Some(640.0),
            Self::Default => Some(768.0),
            Self::Full => None,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Narrow => "narrow",
            Self::Default => "default",
            Self::Full => "full",
        }
    }
}

/// The typeface used for body text inside notes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum EditorFont {
    #[default]
    Sans,
    Serif,
    Mono,
}

impl EditorFont {
    /// Every choice, in the order Settings offers them.
    pub const ALL: [Self; 3] = [Self::Sans, Self::Serif, Self::Mono];

    pub fn title(self) -> &'static str {
        self.title_in(crate::i18n::Lang::En)
    }

    pub fn title_in(self, lang: crate::i18n::Lang) -> &'static str {
        match self {
            Self::Sans => lang.pick("Sans", "Sans", "Sans"),
            Self::Serif => lang.pick("Serif", "Serif", "Serif"),
            Self::Mono => lang.pick("Monospace", "Monospace", "Monoespaciada"),
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Sans => "sans",
            Self::Serif => "serif",
            Self::Mono => "mono",
        }
    }
}

/// The display language chosen on this device.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LanguageChoice {
    /// Follow the operating system's locale.
    #[default]
    System,
    En,
    Fr,
    Es,
}

impl LanguageChoice {
    /// Every choice, in the order Settings offers them.
    pub const ALL: [Self; 4] = [Self::System, Self::En, Self::Fr, Self::Es];

    /// The label shown in Settings. Native names stay in their own language.
    pub fn title(self) -> &'static str {
        self.title_in(crate::i18n::Lang::En)
    }

    /// The label shown in Settings, localized for `lang`.
    pub fn title_in(self, lang: crate::i18n::Lang) -> &'static str {
        match self {
            Self::System => lang.pick("System default", "Par défaut (système)", "Según el sistema"),
            Self::En => "English",
            Self::Fr => "Français",
            Self::Es => "Español",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::En => "en",
            Self::Fr => "fr",
            Self::Es => "es",
        }
    }
}

/// The zoom levels, in percent, that zoom in and zoom out step through,
/// as in a web browser.
pub const ZOOM_LEVELS: [u16; 11] = [50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200];

/// The zoom level Actual size returns to.
pub const ACTUAL_SIZE: u16 = 100;

/// This device's choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Preferences {
    pub appearance: Appearance,
    pub editor_font: EditorFont,
    pub text_size: TextSize,
    /// How wide every open note's lines run.
    pub line_width: LineWidth,
    /// The zoom level in percent, one of [`ZOOM_LEVELS`].
    pub zoom: u16,
    /// Whether every open note marks misspelled words, where the system
    /// has a spell checker.
    pub spell_check: bool,
    /// Whether a page with a sidebar of its own, such as Calendar or Tasks,
    /// shows the file tree under it too. The Files page always does.
    pub files_in_every_sidebar: bool,
    /// Whether the sidebar file tree shows `.md` extensions on Markdown files.
    pub show_file_extensions: bool,
    /// The display language chosen on this device.
    pub language: LanguageChoice,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            editor_font: EditorFont::default(),
            text_size: TextSize::default(),
            line_width: LineWidth::default(),
            zoom: ACTUAL_SIZE,
            spell_check: true,
            files_in_every_sidebar: false,
            show_file_extensions: false,
            language: LanguageChoice::default(),
        }
    }
}

impl Preferences {
    /// The zoom level as a factor: 1.0 at 100%.
    pub fn zoom_factor(&self) -> f32 {
        f32::from(self.zoom) / 100.0
    }

    /// The zoom level one step from the current one: up when `steps` is
    /// positive, down when it is negative, and no further than either end.
    pub(crate) fn zoom_step(&self, steps: isize) -> u16 {
        let position = |zoom| ZOOM_LEVELS.iter().position(|level| *level == zoom);
        let current = position(self.zoom)
            .or_else(|| position(ACTUAL_SIZE))
            .unwrap_or_default();
        let index = current
            .saturating_add_signed(steps)
            .min(ZOOM_LEVELS.len() - 1);
        ZOOM_LEVELS[index]
    }
}

/// The file's shape, read field by field so one unreadable choice falls
/// back to its default alone.
#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Saved {
    appearance: Value,
    editor_font: Value,
    text_size: Value,
    line_width: Value,
    zoom: Value,
    spell_check: Value,
    files_in_every_sidebar: Value,
    show_file_extensions: Value,
    language: Value,
}

impl From<Saved> for Preferences {
    fn from(saved: Saved) -> Self {
        let defaults = Self::default();
        let appearance = Appearance::ALL
            .into_iter()
            .find(|appearance| saved.appearance.as_str() == Some(appearance.key()))
            .unwrap_or(defaults.appearance);
        let editor_font = EditorFont::ALL
            .into_iter()
            .find(|font| saved.editor_font.as_str() == Some(font.key()))
            .unwrap_or(defaults.editor_font);
        let text_size = TextSize::ALL
            .into_iter()
            .find(|size| saved.text_size.as_str() == Some(size.key()))
            .unwrap_or(defaults.text_size);
        let line_width = LineWidth::ALL
            .into_iter()
            .find(|width| saved.line_width.as_str() == Some(width.key()))
            .unwrap_or(defaults.line_width);
        let zoom = ZOOM_LEVELS
            .into_iter()
            .find(|level| saved.zoom.as_u64() == Some(u64::from(*level)))
            .unwrap_or(defaults.zoom);
        let spell_check = saved.spell_check.as_bool().unwrap_or(defaults.spell_check);
        let files_in_every_sidebar = saved
            .files_in_every_sidebar
            .as_bool()
            .unwrap_or(defaults.files_in_every_sidebar);
        let show_file_extensions = saved
            .show_file_extensions
            .as_bool()
            .unwrap_or(defaults.show_file_extensions);
        let language = LanguageChoice::ALL
            .into_iter()
            .find(|choice| saved.language.as_str() == Some(choice.key()))
            .unwrap_or(defaults.language);
        Self {
            appearance,
            editor_font,
            text_size,
            line_width,
            zoom,
            spell_check,
            files_in_every_sidebar,
            show_file_extensions,
            language,
        }
    }
}

impl From<&Preferences> for Saved {
    fn from(preferences: &Preferences) -> Self {
        Self {
            appearance: preferences.appearance.key().into(),
            editor_font: preferences.editor_font.key().into(),
            text_size: preferences.text_size.key().into(),
            line_width: preferences.line_width.key().into(),
            zoom: preferences.zoom.into(),
            spell_check: preferences.spell_check.into(),
            files_in_every_sidebar: preferences.files_in_every_sidebar.into(),
            show_file_extensions: preferences.show_file_extensions.into(),
            language: preferences.language.key().into(),
        }
    }
}

/// Reads and writes `preferences.json` in the app data folder.
pub(crate) struct PreferencesStore {
    store: JsonStore<Saved>,
}

impl PreferencesStore {
    pub(crate) fn new(app_data: &Path) -> Self {
        Self {
            store: JsonStore::new(app_data.join("preferences.json"), "preferences"),
        }
    }

    /// The saved choices. A missing or unreadable file, or an unreadable
    /// choice in it, comes back as the default.
    pub(crate) fn load(&self) -> Preferences {
        self.store.load().into()
    }

    /// Save the choices. A failure goes to the log: they still apply
    /// until Noura quits.
    pub(crate) fn save(&self, preferences: &Preferences) {
        if let Err(error) = self.store.save(&preferences.into()) {
            tracing::warn!(%error, "the preferences could not be saved");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_choice_round_trips_and_falls_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = PreferencesStore::new(dir.path());
        assert_eq!(store.load().language, LanguageChoice::System);

        for choice in LanguageChoice::ALL {
            let prefs = Preferences {
                language: choice,
                ..Preferences::default()
            };
            store.save(&prefs);
            assert_eq!(store.load().language, choice);
        }

        let json = std::fs::read_to_string(dir.path().join("preferences.json")).unwrap();
        assert!(json.contains("\"language\": \"es\""), "{json}");

        let serialized = serde_json::to_string(&LanguageChoice::System).unwrap();
        assert_eq!(serialized, "\"system\"");

        std::fs::write(
            dir.path().join("preferences.json"),
            b"{\"language\": \"de\", \"zoom\": 125}",
        )
        .unwrap();
        let loaded = store.load();
        assert_eq!(loaded.language, LanguageChoice::System);
        assert_eq!(loaded.zoom, 125);
    }

    #[test]
    fn spanish_text_size_and_system_language_labels_are_grammatical_and_concise() {
        use crate::i18n::Lang;
        assert_eq!(TextSize::Small.title_in(Lang::Es), "Pequeño");
        assert_eq!(TextSize::Small.title_in(Lang::Fr), "Petite");
        assert_eq!(
            LanguageChoice::System.title_in(Lang::Es),
            "Según el sistema"
        );
    }
}

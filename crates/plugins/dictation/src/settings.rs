//! Dictation's settings: your custom words, how the shortcut starts and
//! stops a recording, and how the text goes in. Dictation works across the
//! whole computer, so they belong to this device, the same in every
//! workspace, and Noura keeps them in its app data as
//! `plugin-settings/dictation.yaml`. A value the plugin can't read counts
//! as its default.

use plugin_sdk::{
    locale::{self, Lang},
    paste::Method,
    recording_signals::{Position, Signals},
};
use serde_json::{Value, json};

use crate::activation::Mode;

/// How the text goes into the app you're typing in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum PasteMethod {
    /// Through the clipboard, which Noura puts back afterwards.
    #[default]
    Clipboard,
    /// Key by key, for apps that refuse a paste.
    Typing,
}

impl PasteMethod {
    /// Each method, its value in the settings file and its label.
    pub(crate) const ALL: [(Self, &'static str, &'static str); 2] = [
        (Self::Clipboard, "clipboard", "Clipboard"),
        (Self::Typing, "typing", "Typing"),
    ];

    pub(crate) fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Clipboard => lang.pick("Clipboard", "Presse-papiers", "Portapapeles"),
            Self::Typing => lang.pick("Typing", "Saisie", "Escritura"),
        }
    }

    pub(crate) fn value(self) -> &'static str {
        match self {
            Self::Clipboard => "clipboard",
            Self::Typing => "typing",
        }
    }

    pub(crate) fn from_value(value: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(_, known, _)| *known == value)
            .map(|(method, ..)| *method)
    }

    pub(crate) fn method(self) -> Method {
        match self {
            Self::Clipboard => Method::Clipboard,
            Self::Typing => Method::Typing,
        }
    }
}

/// Where the indicator shows while you dictate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Indicator {
    #[default]
    Top,
    Bottom,
    Off,
}

impl Indicator {
    pub(crate) const ALL: [Self; 3] = [Self::Top, Self::Bottom, Self::Off];

    pub(crate) fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Top => lang.pick("Top", "En haut", "Arriba"),
            Self::Bottom => lang.pick("Bottom", "En bas", "Abajo"),
            Self::Off => lang.pick("Off", "Désactivé", "Desactivado"),
        }
    }

    pub(crate) fn value(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Off => "off",
        }
    }

    pub(crate) fn from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.value() == value)
    }

    pub(crate) fn position(self) -> Option<Position> {
        match self {
            Self::Top => Some(Position::Top),
            Self::Bottom => Some(Position::Bottom),
            Self::Off => None,
        }
    }
}

/// What the settings file holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Settings {
    pub(crate) words: Vec<String>,
    pub(crate) activation: Mode,
    pub(crate) paste: PasteMethod,
    pub(crate) indicator: Indicator,
    pub(crate) sounds: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            words: Vec::new(),
            activation: Mode::default(),
            paste: PasteMethod::default(),
            indicator: Indicator::default(),
            sounds: true,
        }
    }
}

impl Settings {
    /// The keys the settings take.
    pub(crate) const KEYS: [&'static str; 5] =
        ["words", "activation", "paste", "indicator", "sounds"];

    pub(crate) fn signals(&self) -> Signals {
        Signals {
            indicator: self.indicator.position(),
            sounds: self.sounds,
        }
    }

    /// The settings in a JSON object. Anything
    /// missing or unreadable keeps its default, so a hand edit gone wrong
    /// costs only that value.
    pub(crate) fn from_properties(properties: &str) -> Self {
        let value: Value = serde_json::from_str(properties).unwrap_or(Value::Null);
        let mut words: Vec<String> = Vec::new();
        for word in value["words"].as_array().into_iter().flatten() {
            if let Some(word) = word.as_str().and_then(crate::words::clean_word)
                && !words.contains(&word)
            {
                words.push(word);
            }
        }
        Self {
            words,
            activation: value["activation"]
                .as_str()
                .and_then(Mode::from_value)
                .unwrap_or_default(),
            paste: value["paste"]
                .as_str()
                .and_then(PasteMethod::from_value)
                .unwrap_or_default(),
            indicator: value["indicator"]
                .as_str()
                .and_then(Indicator::from_value)
                .unwrap_or_default(),
            sounds: value["sounds"].as_bool().unwrap_or(true),
        }
    }

    /// The properties to write, as a JSON object.
    pub(crate) fn to_properties(&self) -> String {
        json!({
            "words": self.words,
            "activation": self.activation.value(),
            "paste": self.paste.value(),
            "indicator": self.indicator.value(),
            "sounds": self.sounds,
        })
        .to_string()
    }
}

/// A change you made on the settings page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Change {
    AddWord(String),
    RemoveWord(String),
    Activation(Mode),
    Paste(PasteMethod),
    Indicator(Indicator),
    Sounds(bool),
}

impl Change {
    /// `settings` with the change made, or why it can't be.
    pub(crate) fn apply(&self, settings: &Settings) -> Result<Settings, String> {
        let mut changed = settings.clone();
        match self {
            Self::AddWord(word) => {
                let lang = locale::lang();
                let Some(word) = crate::words::clean_word(word) else {
                    let max = crate::words::LONGEST_WORD;
                    return Err(match lang {
                        Lang::En => format!("Use 1 to {max} characters."),
                        Lang::Fr => format!("Utilisez entre 1 et {max} caractères."),
                        Lang::Es => format!("Usa entre 1 y {max} caracteres."),
                    });
                };
                if changed.words.contains(&word) {
                    return Err(match lang {
                        Lang::En => format!("\u{201c}{word}\u{201d} is already in the list."),
                        Lang::Fr => format!("«\u{a0}{word}\u{a0}» figure déjà dans la liste."),
                        Lang::Es => format!("«{word}» ya está en la lista."),
                    });
                }
                changed.words.push(word);
            }
            Self::RemoveWord(word) => changed.words.retain(|known| known != word),
            Self::Activation(mode) => changed.activation = *mode,
            Self::Paste(method) => changed.paste = *method,
            Self::Indicator(indicator) => changed.indicator = *indicator,
            Self::Sounds(on) => changed.sounds = *on,
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Change, Indicator, PasteMethod, Settings};
    use crate::activation::Mode;

    #[test]
    fn no_settings_are_the_defaults() {
        let defaults = Settings::from_properties("{}");
        assert_eq!(defaults, Settings::default());
        assert_eq!(defaults.activation, Mode::HoldOrToggle);
        assert_eq!(defaults.paste, PasteMethod::Clipboard);
        assert_eq!(defaults.indicator, Indicator::Top);
        assert!(defaults.sounds);
    }

    #[test]
    fn what_the_plugin_writes_reads_back() {
        let settings = Settings {
            words: vec!["Noura".into(), "ChargeBee".into()],
            activation: Mode::Toggle,
            paste: PasteMethod::Typing,
            indicator: Indicator::Bottom,
            sounds: false,
        };
        let written: serde_json::Value = serde_json::from_str(&settings.to_properties()).unwrap();
        assert_eq!(
            written,
            json!({
                "words": ["Noura", "ChargeBee"],
                "activation": "toggle",
                "paste": "typing",
                "indicator": "bottom",
                "sounds": false,
            })
        );
        assert_eq!(
            Settings::from_properties(&settings.to_properties()),
            settings
        );
    }
    #[test]
    fn a_hand_edit_gone_wrong_keeps_the_rest() {
        let settings = Settings::from_properties(
            &json!({
                "words": ["Noura", 7, "  Noura ", "<b>", ""],
                "activation": "sometimes",
                "paste": "typing",
                "indicator": "left",
                "sounds": "loud",
            })
            .to_string(),
        );
        assert_eq!(settings.words, ["Noura", "b"]);
        assert_eq!(settings.activation, Mode::HoldOrToggle);
        assert_eq!(settings.paste, PasteMethod::Typing);
        assert_eq!(settings.indicator, Indicator::Top);
        assert!(settings.sounds);
        assert_eq!(Settings::from_properties("not json"), Settings::default());
    }

    #[test]
    fn a_word_goes_in_once_and_comes_out() {
        let settings = Settings::default();
        let added = Change::AddWord(" Noura ".into()).apply(&settings).unwrap();
        assert_eq!(added.words, ["Noura"]);
        assert_eq!(
            Change::AddWord("Noura".into()).apply(&added).unwrap_err(),
            "\u{201c}Noura\u{201d} is already in the list."
        );
        assert_eq!(
            Change::AddWord("  ".into()).apply(&added).unwrap_err(),
            "Use 1 to 50 characters."
        );
        let removed = Change::RemoveWord("Noura".into()).apply(&added).unwrap();
        assert!(removed.words.is_empty());
    }
}

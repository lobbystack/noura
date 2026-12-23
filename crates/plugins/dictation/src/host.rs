//! What Dictation asks of Noura, behind a trait so the tests can stand in
//! for the kernel: a fake engine's recordings, a paste that writes down
//! what it pasted, and settings in memory. [`Kernel`] is the real one,
//! through the plugin interface.

use plugin_sdk::{
    Error,
    config::{self, ConfigError, Scope},
    locale,
    menu_bar::{self, Entry},
    navigation::{self, SettingsSection},
    notifications::{self, Action, Notification},
    paste::{self, Method},
    recording_signals::{self, Outcome, Signals},
    speech::{self, Model, Preferences, Recording, RecordingOptions, Source},
};
use serde_json::{Map, Value};

use crate::settings::Settings;

/// The settings as the plugin read them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stored {
    /// What the tests' kernel checks a write against. Noura keeps its own.
    pub(crate) revision: String,
    /// The keys this version doesn't know, which a write keeps.
    pub(crate) others: Map<String, Value>,
    pub(crate) settings: Settings,
}

/// Why reading the settings failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ReadError {
    /// The file holds nothing Noura can read. Holds what is wrong.
    Invalid(String),
    Failed,
}

/// Why writing the settings failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WriteError {
    /// The settings changed since the plugin read them.
    Changed,
    Failed,
}

pub(crate) trait Host {
    /// Start recording the microphone with this plugin's model, microphone
    /// and language, showing and playing `signals`. The error is in words
    /// for you.
    fn start(&self, signals: Signals) -> Result<String, String>;
    /// The recording goes on with the keys up.
    fn hands_free(&self, id: &str);
    /// Whether the next recording waits for this one's text.
    fn next_waiting(&self, id: &str, waiting: bool);
    /// Say what became of a finished recording's text.
    fn outcome(&self, id: &str, outcome: Outcome);
    /// Whether this desktop can show the indicator.
    fn indicator_available(&self) -> bool;
    fn preview(&self, signals: Signals);
    fn stop(&self, id: &str) -> Result<(), String>;
    fn cancel(&self, id: &str);
    fn read(&self, id: &str) -> Option<Recording>;
    fn forget(&self, id: &str);
    /// Paste `text` into the focused app. The error is in words for you.
    fn paste(&self, text: &str, method: Method) -> Result<(), String>;
    fn copy(&self, text: &str);
    fn remember(&self, text: &str);
    fn last_dictation(&self) -> Option<String>;
    fn models(&self) -> Vec<Model>;
    fn preferences(&self) -> Option<Preferences>;
    fn set_preferences(&self, preferences: &Preferences);
    fn set_menu(&self, entries: &[Entry]);
    /// Show the notification `id`, with actions by ID and label.
    fn notify(&self, id: &str, title: &str, body: &str, actions: &[(&str, &str)]);
    fn withdraw(&self, id: &str);
    /// Open Settings on Speech, where you download models.
    fn open_speech_settings(&self);
    /// This device's settings, or `None` when none are saved yet.
    fn read_settings(&self) -> Result<Option<Stored>, ReadError>;
    /// Save `settings` over `read`, what [`Self::read_settings`] gave.
    fn write_settings(&self, read: Option<&Stored>, settings: &Settings) -> Result<(), WriteError>;
}

/// Noura, through the plugin interface.
pub(crate) struct Kernel;

fn words(error: Error) -> String {
    let lang = locale::lang();
    match error {
        Error::Failed(message) => message,
        Error::CapabilityNotDeclared(_) => lang
            .pick(
                "Noura's speech isn't allowed for Dictation.",
                "La reconnaissance vocale de Noura n'est pas autorisée pour la dictée.",
                "El reconocimiento de voz de Noura no está permitido para Dictado.",
            )
            .to_owned(),
        _ => lang
            .pick(
                "Dictation couldn't start. Try again.",
                "La dictée n'a pas pu démarrer. Réessayez.",
                "Dictado no pudo iniciar. Inténtalo de nuevo.",
            )
            .to_owned(),
    }
}

impl Host for Kernel {
    fn start(&self, signals: Signals) -> Result<String, String> {
        recording_signals::start(
            &RecordingOptions {
                sources: vec![Source::Microphone],
                model: None,
                microphone: None,
                language: None,
            },
            signals,
        )
        .map_err(words)
    }

    fn hands_free(&self, id: &str) {
        let _ = recording_signals::hands_free(id);
    }

    fn next_waiting(&self, id: &str, waiting: bool) {
        let _ = recording_signals::set_next_waiting(id, waiting);
    }

    fn outcome(&self, id: &str, outcome: Outcome) {
        let _ = recording_signals::finish(id, outcome);
    }

    fn indicator_available(&self) -> bool {
        recording_signals::indicator_available().unwrap_or(true)
    }

    fn preview(&self, signals: Signals) {
        let _ = recording_signals::preview(signals);
    }

    fn stop(&self, id: &str) -> Result<(), String> {
        speech::stop(id).map_err(words)
    }

    fn cancel(&self, id: &str) {
        let _ = speech::cancel(id);
    }

    fn read(&self, id: &str) -> Option<Recording> {
        speech::read_recording(id).ok()
    }

    fn forget(&self, id: &str) {
        let _ = speech::forget(id);
    }

    fn paste(&self, text: &str, method: Method) -> Result<(), String> {
        let lang = locale::lang();
        paste::paste(text, method).map_err(|error| match error {
            Error::Failed(message) => message,
            Error::CapabilityNotDeclared(_) => lang
                .pick(
                    "Pasting isn't allowed for Dictation.",
                    "Le collage n'est pas autorisé pour la dictée.",
                    "No se permite pegar en Dictado.",
                )
                .to_owned(),
            _ => lang
                .pick(
                    "Dictation couldn't paste. Use Copy Last Dictation.",
                    "La dictée n'a pas pu coller le texte. Utilisez Copier la dernière dictée.",
                    "Dictado no pudo pegar el texto. Usa Copiar último dictado.",
                )
                .to_owned(),
        })
    }

    fn copy(&self, text: &str) {
        let _ = paste::copy(text);
    }

    fn remember(&self, text: &str) {
        let _ = speech::remember_dictation(text);
    }

    fn last_dictation(&self) -> Option<String> {
        speech::last_dictation().ok().flatten()
    }

    fn models(&self) -> Vec<Model> {
        speech::models().unwrap_or_default()
    }

    fn preferences(&self) -> Option<Preferences> {
        speech::read_preferences().ok()
    }

    fn set_preferences(&self, preferences: &Preferences) {
        let _ = speech::set_preferences(preferences);
    }

    fn set_menu(&self, entries: &[Entry]) {
        let _ = menu_bar::set_entries(entries);
    }

    fn notify(&self, id: &str, title: &str, body: &str, actions: &[(&str, &str)]) {
        let _ = notifications::notify(&Notification {
            id: id.to_owned(),
            title: title.to_owned(),
            body: body.to_owned(),
            actions: actions
                .iter()
                .map(|(id, label)| Action {
                    id: (*id).to_owned(),
                    label: (*label).to_owned(),
                })
                .collect(),
        });
    }

    fn withdraw(&self, id: &str) {
        let _ = notifications::withdraw(id);
    }

    fn open_speech_settings(&self) {
        let _ = navigation::open_settings(SettingsSection::Speech);
    }

    /// Dictation works across the whole computer, so its settings are
    /// this device's, the same in every workspace.
    fn read_settings(&self) -> Result<Option<Stored>, ReadError> {
        let json = match config::load_json(Scope::Device) {
            Ok(Some(json)) => json,
            Ok(None) => return Ok(None),
            Err(ConfigError::SettingsInvalid(problem)) => return Err(ReadError::Invalid(problem)),
            Err(_) => return Err(ReadError::Failed),
        };
        let mut others: Map<String, Value> = serde_json::from_str(&json).unwrap_or_default();
        for key in Settings::KEYS {
            others.remove(key);
        }
        Ok(Some(Stored {
            revision: String::new(),
            others,
            settings: Settings::from_properties(&json),
        }))
    }

    fn write_settings(&self, read: Option<&Stored>, settings: &Settings) -> Result<(), WriteError> {
        let mut written = read.map(|read| read.others.clone()).unwrap_or_default();
        if let Ok(Value::Object(known)) = serde_json::from_str(&settings.to_properties()) {
            written.extend(known);
        }
        config::save_json(Scope::Device, &Value::Object(written).to_string()).map_err(|error| {
            match error {
                ConfigError::SettingsChanged => WriteError::Changed,
                _ => WriteError::Failed,
            }
        })
    }
}

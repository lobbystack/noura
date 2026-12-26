//! The plugin's settings and its page in Settings. They live in the
//! workspace's settings, which sync, with the Summary's prompt under
//! `prompt`: anarlog's `custom_summary_instructions`, which replace the
//! default format requirements. System audio is a choice of this device,
//! which the kernel's speech preferences keep.

use std::collections::{BTreeMap, BTreeSet};

use plugin_sdk::{
    Error, Event, Node, Value, View, ai,
    config::{self, ConfigError, Scope},
    locale::{self, Lang},
    speech,
};
use serde_json::{Map, json};

use crate::prompt;

/// Where a new Transcription goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FolderRule {
    /// In the folder of the project you pick, otherwise `Meetings/`.
    Project,
    /// Always in `Meetings/`.
    Meetings,
}

/// What happens to a recording's audio once its Transcript is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Audio {
    /// Noura drops it.
    None,
    /// A WAV file in the Transcription's folder, which syncs.
    Folder,
    /// In this device's app data folder for `audio_days` days.
    Device,
}

/// The settings, as the file holds them, or the defaults.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Settings {
    pub(crate) folder: FolderRule,
    /// The AI provider's ID, or none for your first.
    pub(crate) provider: Option<String>,
    /// The Summary's language, an ISO 639-1 code, or none for the one
    /// Settings, Speech holds.
    pub(crate) language: Option<String>,
    pub(crate) audio: Audio,
    pub(crate) audio_days: u32,
    /// Your prompt, or empty for anarlog's default format requirements.
    pub(crate) prompt: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            folder: FolderRule::Project,
            provider: None,
            language: None,
            audio: Audio::None,
            audio_days: 30,
            prompt: String::new(),
        }
    }
}

impl Settings {
    /// The settings now. A value that doesn't fit, or settings Noura can't
    /// read, take their defaults.
    pub(crate) fn read() -> Self {
        Self::of(&config::load_object(Scope::Workspace).unwrap_or_default())
    }

    fn of(properties: &Map<String, serde_json::Value>) -> Self {
        let text = |key: &str| {
            properties
                .get(key)
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_owned)
        };
        let defaults = Self::default();
        Self {
            folder: match text("folder").as_deref() {
                Some("meetings") => FolderRule::Meetings,
                _ => FolderRule::Project,
            },
            provider: text("provider"),
            language: text("language"),
            audio: match text("audio").as_deref() {
                Some("folder") => Audio::Folder,
                Some("device") => Audio::Device,
                _ => Audio::None,
            },
            audio_days: properties
                .get("audio_days")
                .and_then(serde_json::Value::as_u64)
                .and_then(|days| u32::try_from(days).ok())
                .filter(|days| *days > 0)
                .unwrap_or(defaults.audio_days),
            prompt: properties
                .get("prompt")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .unwrap_or_default()
                .to_owned(),
        }
    }

    /// The language the Summary is written in: the setting, then the one
    /// Settings, Speech holds.
    pub(crate) fn summary_language(&self) -> Option<String> {
        self.language.clone().or_else(|| {
            speech::read_preferences()
                .ok()
                .and_then(|preferences| preferences.language)
        })
    }
}

/// Set `properties` and, when given, the prompt, an empty one removing
/// it, in the workspace's settings. Other keys keep their values.
fn save(properties: serde_json::Value, prompt: Option<String>) -> Result<(), String> {
    config::update(Scope::Workspace, |settings| {
        if let serde_json::Value::Object(properties) = &properties {
            settings.extend(properties.clone());
        }
        match &prompt {
            Some(prompt) if prompt.is_empty() => {
                settings.remove("prompt");
            }
            Some(prompt) => {
                settings.insert("prompt".into(), json!(prompt));
            }
            None => {}
        }
    })
    .map(drop)
    .map_err(|error| {
        let lang = locale::lang();
        match error {
            ConfigError::SettingsInvalid(_) => lang
                .pick(
                    "Noura couldn't save the setting. The settings file can't be read.",
                    "Noura n'a pas pu enregistrer le réglage. Le fichier de réglages est illisible.",
                    "Noura no pudo guardar el ajuste. No se puede leer el archivo de ajustes.",
                )
                .to_owned(),
            ConfigError::TooLarge => lang
                .pick(
                    "Noura couldn't save the setting: it's too long.",
                    "Noura n'a pas pu enregistrer le réglage : il est trop long.",
                    "Noura no pudo guardar el ajuste: es demasiado largo.",
                )
                .to_owned(),
            _ => lang
                .pick(
                    "Noura couldn't save the setting. Try again.",
                    "Noura n'a pas pu enregistrer le réglage. Réessayez.",
                    "Noura no pudo guardar el ajuste. Inténtalo de nuevo.",
                )
                .to_owned(),
        }
    })
}

/// `text` as a JSON string, or `null` when it's empty or missing.
fn null_or(text: Option<&str>) -> serde_json::Value {
    text.filter(|text| !text.is_empty())
        .map_or(serde_json::Value::Null, |text| json!(text))
}

/// The part with the summary's prompt, closed until you open it.
const SUMMARY_SECTION: &str = "summary-section";

/// The page's state between calls: what the last save said, and whether the
/// summary's prompt shows.
pub(crate) struct Page {
    pub(crate) notice: Option<String>,
    prompt_open: bool,
}

pub(crate) static PAGE: std::sync::Mutex<Page> = std::sync::Mutex::new(Page {
    notice: None,
    prompt_open: false,
});

fn page() -> std::sync::MutexGuard<'static, Page> {
    PAGE.lock().unwrap_or_else(|error| error.into_inner())
}

fn days_choices(lang: Lang) -> [(&'static str, &'static str); 4] {
    [
        ("1", lang.pick("1 day", "1 jour", "1 día")),
        ("7", lang.pick("7 days", "7 jours", "7 días")),
        ("30", lang.pick("30 days", "30 jours", "30 días")),
        ("90", lang.pick("90 days", "90 jours", "90 días")),
    ]
}

/// The languages the downloaded models transcribe, or every model's when
/// none is downloaded, with their names, by name.
fn languages(lang: Lang) -> Vec<(String, String)> {
    let models = speech::models().unwrap_or_default();
    let downloaded: Vec<_> = models.iter().filter(|model| model.downloaded).collect();
    let chosen = if downloaded.is_empty() {
        models.iter().collect()
    } else {
        downloaded
    };
    let codes: BTreeSet<String> = chosen
        .iter()
        .flat_map(|model| model.languages.iter().cloned())
        .collect();
    named(codes, lang)
}

/// Each language of `codes` once, as its code and its name in `lang`, by
/// name. A Summary's language has no region, so `en-GB` and `en-US` are
/// both English, under the shortest code that means it.
fn named(codes: BTreeSet<String>, lang: Lang) -> Vec<(String, String)> {
    let mut by_name: BTreeMap<String, String> = BTreeMap::new();
    for code in codes {
        let name = language_names::name_in(&code, lang);
        let known = by_name.entry(name).or_insert_with(|| code.clone());
        if code.len() < known.len() {
            *known = code;
        }
    }
    let mut named: Vec<(String, String)> = by_name
        .into_iter()
        .map(|(name, code)| (code, name))
        .collect();
    // "Árabe" sorts among the A's.
    named.sort_by_key(|(_, name)| name.replace('Á', "A"));
    named
}

/// The choice among `choices` that `code` picks: its own, or the one with
/// its language's name, or a new one.
fn chosen_language(choices: &mut Vec<(String, String)>, code: &str, lang: Lang) -> String {
    if choices.iter().any(|(known, _)| known == code) {
        return code.to_owned();
    }
    let name = language_names::name_in(code, lang);
    if let Some((known, _)) = choices.iter().find(|(_, shown)| *shown == name) {
        return known.clone();
    }
    choices.push((code.to_owned(), name));
    code.to_owned()
}

/// The page's nodes.
pub(crate) fn render() -> Vec<Node> {
    let lang = locale::lang();
    let settings = Settings::read();
    let mut view = View::panel(
        "settings",
        Some(lang.pick("Transcription", "Transcription", "Transcripción")),
    );
    view.choice_input(
        View::ROOT,
        "folder",
        lang.pick("Folder", "Dossier", "Carpeta"),
        &[
            (
                "project",
                lang.pick(
                    "Project folder",
                    "Dossier du projet",
                    "Carpeta del proyecto",
                ),
            ),
            ("meetings", lang.pick("Meetings", "Réunions", "Reuniones")),
        ],
        Some(match settings.folder {
            FolderRule::Project => "project",
            FolderRule::Meetings => "meetings",
        }),
    );

    // Without a provider there's nothing to choose yet.
    let providers = ai::providers().unwrap_or_default();
    let choose_provider = !providers.is_empty() || settings.provider.is_some();
    let mut provider_choices: Vec<(String, String)> = vec![(
        "first".into(),
        lang.pick("Automatic", "Automatique", "Automático").into(),
    )];
    provider_choices.extend(
        providers
            .iter()
            .map(|provider| (provider.id.clone(), provider.name.clone())),
    );
    if let Some(id) = &settings.provider
        && !providers.iter().any(|provider| &provider.id == id)
    {
        provider_choices.push((
            id.clone(),
            lang.pick(
                "Missing provider",
                "Fournisseur manquant",
                "Proveedor faltante",
            )
            .into(),
        ));
    }
    let provider_refs: Vec<(&str, &str)> = provider_choices
        .iter()
        .map(|(id, name)| (id.as_str(), name.as_str()))
        .collect();
    if choose_provider {
        view.choice_input(
            View::ROOT,
            "provider",
            lang.pick("Provider", "Fournisseur", "Proveedor"),
            &provider_refs,
            Some(settings.provider.as_deref().unwrap_or("first")),
        );
    }

    let mut language_choices: Vec<(String, String)> = vec![(
        "speech".into(),
        lang.pick(
            "Same as the speech model",
            "Celle du modèle vocal",
            "El del modelo de voz",
        )
        .into(),
    )];
    language_choices.extend(languages(lang));
    let language = settings.language.as_deref().map_or_else(
        || "speech".to_owned(),
        |code| chosen_language(&mut language_choices, code, lang),
    );
    let language_refs: Vec<(&str, &str)> = language_choices
        .iter()
        .map(|(id, name)| (id.as_str(), name.as_str()))
        .collect();
    view.choice_input(
        View::ROOT,
        "language",
        lang.pick("Language", "Langue", "Idioma"),
        &language_refs,
        Some(&language),
    );

    let system_audio = speech::read_preferences()
        .map(|preferences| preferences.system_audio)
        .unwrap_or(false);
    view.input(
        View::ROOT,
        "system-audio",
        lang.pick("System audio", "Audio système", "Audio del sistema"),
        Value::Checkbox(system_audio),
    );

    view.choice_input(
        View::ROOT,
        "audio",
        lang.pick("Keep audio", "Conserver l'audio", "Conservar audio"),
        &[
            (
                "none",
                lang.pick("Don't keep", "Ne pas conserver", "No conservar"),
            ),
            (
                "folder",
                lang.pick("In the folder", "Dans le dossier", "En la carpeta"),
            ),
            (
                "device",
                lang.pick("On this device", "Sur cet appareil", "En este dispositivo"),
            ),
        ],
        Some(match settings.audio {
            Audio::None => "none",
            Audio::Folder => "folder",
            Audio::Device => "device",
        }),
    );
    match settings.audio {
        Audio::Folder => {
            view.text(
                View::ROOT,
                "audio-syncs",
                lang.pick(
                    "Audio in the folder syncs.",
                    "L'audio placé dans le dossier est synchronisé.",
                    "El audio en la carpeta se sincroniza.",
                ),
            );
        }
        Audio::Device => {
            let days_list = days_choices(lang);
            let days = settings.audio_days.to_string();
            let chosen = if days_list.iter().any(|(id, _)| *id == days) {
                days.as_str()
            } else {
                "30"
            };
            view.choice_input(
                View::ROOT,
                "audio-days",
                lang.pick("Keep for", "Conserver pendant", "Conservar durante"),
                &days_list,
                Some(chosen),
            );
        }
        Audio::None => {}
    }

    let summary = view.section(
        View::ROOT,
        SUMMARY_SECTION,
        lang.pick(
            "Summary prompt",
            "Consigne du résumé",
            "Instrucciones del resumen",
        ),
        None,
        Some(page().prompt_open),
    );
    let form = view.form(
        summary,
        "prompt-form",
        lang.pick(
            "Summary prompt",
            "Consigne du résumé",
            "Instrucciones del resumen",
        ),
        lang.pick("Save prompt", "Enregistrer", "Guardar"),
    );
    let shown = if settings.prompt.is_empty() {
        prompt::DEFAULT_FORMAT.trim()
    } else {
        settings.prompt.as_str()
    };
    view.input(
        form,
        "prompt",
        lang.pick("Prompt", "Consigne", "Instrucciones"),
        Value::Multiline(shown.to_owned()),
    );
    if !settings.prompt.is_empty() {
        view.button(
            summary,
            "reset-prompt",
            lang.pick("Reset prompt", "Réinitialiser", "Restablecer"),
        );
    }
    if let Some(notice) = &page().notice {
        view.text(View::ROOT, "notice", notice);
    }
    view.into_nodes()
}

fn choice(value: &Value) -> Option<&str> {
    match value {
        Value::Choice(choice) => choice.as_deref(),
        _ => None,
    }
}

/// Answer an event on the page.
pub(crate) fn handle(event: Event) {
    let result = match event {
        Event::Changed(field) => match (field.node.as_str(), &field.value) {
            ("folder", value) => save(json!({ "folder": choice(value) }), None),
            ("provider", value) => save(
                json!({ "provider": null_or(choice(value).filter(|id| *id != "first")) }),
                None,
            ),
            ("language", value) => save(
                json!({ "language": null_or(choice(value).filter(|code| *code != "speech")) }),
                None,
            ),
            ("audio", value) => save(json!({ "audio": choice(value) }), None),
            ("audio-days", value) => {
                let days: u32 = choice(value)
                    .and_then(|days| days.parse().ok())
                    .unwrap_or(30);
                save(json!({ "audio_days": days }), None)
            }
            ("system-audio", Value::Checkbox(on)) => set_system_audio(*on).map_err(|error| {
                let why = crate::reason(&error);
                match locale::lang() {
                    Lang::En => format!("Noura couldn't save the setting: {why}"),
                    Lang::Fr => format!("Noura n'a pas pu enregistrer le réglage : {why}"),
                    Lang::Es => format!("Noura no pudo guardar el ajuste: {why}"),
                }
            }),
            _ => Ok(()),
        },
        Event::Submitted(submission) if submission.node == "prompt-form" => {
            let text = submission
                .fields
                .iter()
                .find(|field| field.node == "prompt")
                .and_then(|field| match &field.value {
                    Value::Multiline(text) | Value::Text(text) => Some(text.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            // The default text saved as is stays the default.
            let text = if text.trim() == prompt::DEFAULT_FORMAT.trim() {
                String::new()
            } else {
                text.trim().to_owned()
            };
            if let Err(problem) = prompt::system(None, "2026-01-01", &text) {
                let lang = locale::lang();
                let msg = match problem {
                    prompt::PromptError::UnknownVariables => lang
                        .pick(
                            "The prompt can use only {{ language }} and {{ current_date }}.",
                            "La consigne ne peut utiliser que {{ language }} et {{ current_date }}.",
                            "Las instrucciones solo pueden usar {{ language }} y {{ current_date }}.",
                        )
                        .to_owned(),
                    prompt::PromptError::Invalid(reason) => match lang {
                        Lang::En => format!("The prompt isn't a valid template: {reason}"),
                        Lang::Fr => format!("La consigne n'est pas un modèle valide : {reason}"),
                        Lang::Es => {
                            format!("Las instrucciones no son una plantilla válida: {reason}")
                        }
                    },
                };
                page().notice = Some(msg);
                return;
            }
            save_prompt(text)
        }
        Event::Pressed(node) if node == SUMMARY_SECTION => {
            let mut page = page();
            page.prompt_open = !page.prompt_open;
            return;
        }
        Event::Pressed(node) if node == "reset-prompt" => save_prompt(String::new()),
        _ => Ok(()),
    };
    page().notice = result.err();
}

fn save_prompt(text: String) -> Result<(), String> {
    save(json!({}), Some(text))
}

fn set_system_audio(on: bool) -> Result<(), Error> {
    let mut preferences = speech::read_preferences()?;
    preferences.system_audio = on;
    speech::set_preferences(&preferences)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(codes: &[&str]) -> BTreeSet<String> {
        codes.iter().map(|code| (*code).to_owned()).collect()
    }

    fn pair(code: &str, name: &str) -> (String, String) {
        (code.to_owned(), name.to_owned())
    }

    #[test]
    fn each_language_shows_once_by_its_name() {
        assert_eq!(
            named(
                codes(&["yue", "en-GB", "en-US", "en", "haw", "nb-NO"]),
                Lang::En
            ),
            [
                pair("yue", "Cantonese"),
                pair("en", "English"),
                pair("haw", "Hawaiian"),
                pair("nb-NO", "Norwegian"),
            ]
        );
        assert_eq!(
            named(codes(&["de", "ar"]), Lang::Es),
            [pair("de", "Alemán"), pair("ar", "Árabe")]
        );
    }

    #[test]
    fn a_saved_language_picks_the_choice_with_its_name() {
        let mut choices = named(codes(&["en", "fr"]), Lang::En);
        assert_eq!(chosen_language(&mut choices, "en-GB", Lang::En), "en");
        assert_eq!(choices.len(), 2);
        assert_eq!(chosen_language(&mut choices, "yue", Lang::En), "yue");
        assert_eq!(choices.last(), Some(&pair("yue", "Cantonese")));
    }
}

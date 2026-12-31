//! Dictation's entries in Noura's menu bar or tray menu: Paste Last, then
//! a Speech Model submenu holding the downloaded models. While you dictate,
//! the menu holds Cancel Dictation and Paste Last only.
//! Noura adds Open Noura and Quit Noura below every plugin's entries.

use plugin_sdk::{
    locale::{self, Lang},
    menu_bar::{Entry, EntryKind},
    speech::{Model, Preferences},
};

pub(crate) const PASTE_LAST: &str = "paste-last";
pub(crate) const CANCEL: &str = "cancel";
/// Internal menu-event channel used to cancel an in-progress press when a
/// bare-modifier hold turns into a chord, without changing WIT `0.1.3`.
pub(crate) const CANCEL_SHORTCUT: &str = "cancel-shortcut";
pub(crate) const MODEL_PREFIX: &str = "model:";

const MODEL_MENU: &str = "model";

/// What the menu shows.
pub(crate) struct Inputs<'a> {
    /// Recording, or waiting for the text.
    pub(crate) busy: bool,
    pub(crate) has_last: bool,
    pub(crate) models: &'a [Model],
    pub(crate) preferences: Option<&'a Preferences>,
}

/// The model a dictation uses: the one you chose if it's downloaded,
/// otherwise Noura's recommendation, otherwise the first downloaded one.
pub(crate) fn active_model<'a>(
    models: &'a [Model],
    preferences: Option<&Preferences>,
) -> Option<&'a Model> {
    let downloaded = || models.iter().filter(|model| model.downloaded);
    preferences
        .and_then(|preferences| preferences.model.as_deref())
        .and_then(|chosen| downloaded().find(|model| model.id == chosen))
        .or_else(|| downloaded().find(|model| model.recommended))
        .or_else(|| downloaded().next())
}

fn item(
    id: &str,
    label: &str,
    enabled: bool,
    checked: Option<bool>,
    parent: Option<&str>,
) -> Entry {
    Entry {
        id: id.to_owned(),
        kind: EntryKind::Item,
        label: label.to_owned(),
        enabled,
        checked,
        parent: parent.map(str::to_owned),
    }
}

fn submenu(id: &str, label: &str, enabled: bool, parent: Option<&str>) -> Entry {
    Entry {
        kind: EntryKind::Submenu,
        ..item(id, label, enabled, None, parent)
    }
}

/// Whether two lists of entries show the same menu. The generated types
/// don't compare.
pub(crate) fn same(a: &[Entry], b: &[Entry]) -> bool {
    let key = |entry: &Entry| {
        let kind = match entry.kind {
            EntryKind::Item => 0,
            EntryKind::Submenu => 1,
            EntryKind::Separator => 2,
        };
        (
            entry.id.clone(),
            kind,
            entry.label.clone(),
            entry.enabled,
            entry.checked,
            entry.parent.clone(),
        )
    };
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| key(a) == key(b))
}

/// The entries to show.
pub(crate) fn entries(inputs: &Inputs<'_>) -> Vec<Entry> {
    entries_in(inputs, locale::lang())
}

pub(crate) fn entries_in(inputs: &Inputs<'_>, lang: Lang) -> Vec<Entry> {
    let paste_last = item(
        PASTE_LAST,
        lang.pick(
            "Paste Last",
            "Coller la dernière dictée",
            "Pegar último dictado",
        ),
        inputs.has_last,
        None,
        None,
    );
    if inputs.busy {
        return vec![
            item(
                CANCEL,
                lang.pick("Cancel Dictation", "Annuler la dictée", "Cancelar dictado"),
                true,
                None,
                None,
            ),
            paste_last,
        ];
    }
    let mut entries = vec![paste_last];

    let active = active_model(inputs.models, inputs.preferences);
    let downloaded: Vec<&Model> = inputs
        .models
        .iter()
        .filter(|model| model.downloaded)
        .collect();
    entries.push(submenu(
        MODEL_MENU,
        lang.pick("Speech Model", "Modèle vocal", "Modelo de voz"),
        !downloaded.is_empty(),
        None,
    ));
    for model in &downloaded {
        let chosen = active.is_some_and(|active| active.id == model.id);
        entries.push(item(
            &format!("{MODEL_PREFIX}{}", model.id),
            &model.name,
            true,
            Some(chosen),
            Some(MODEL_MENU),
        ));
    }
    entries
}

#[cfg(test)]
pub(crate) mod tests {
    use plugin_sdk::{
        menu_bar::{Entry, EntryKind},
        speech::{Model, Preferences},
    };

    use super::{Inputs, active_model, entries};

    pub(crate) fn model(id: &str, name: &str, languages: &[&str], downloaded: bool) -> Model {
        Model {
            id: id.into(),
            name: name.into(),
            description: String::new(),
            languages: languages.iter().map(|code| (*code).to_owned()).collect(),
            size: 1,
            streaming: false,
            translation: false,
            downloaded,
            recommended: false,
        }
    }

    pub(crate) fn preferences(model: Option<&str>, language: Option<&str>) -> Preferences {
        Preferences {
            model: model.map(str::to_owned),
            microphone: None,
            system_audio: false,
            language: language.map(str::to_owned),
        }
    }

    /// Each entry as `parent/label` with `[x]` or `[ ]` for a check mark,
    /// `>` for a submenu, `-` for a line and `(off)` when disabled.
    fn shown(entries: &[Entry]) -> Vec<String> {
        entries
            .iter()
            .map(|entry| {
                let mut line = match &entry.parent {
                    Some(parent) => format!("{parent}/"),
                    None => String::new(),
                };
                match entry.kind {
                    EntryKind::Separator => line.push('-'),
                    EntryKind::Submenu => line.push_str(&format!("{} >", entry.label)),
                    EntryKind::Item => {
                        match entry.checked {
                            Some(true) => line.push_str("[x] "),
                            Some(false) => line.push_str("[ ] "),
                            None => {}
                        }
                        line.push_str(&entry.label);
                    }
                }
                if !entry.enabled {
                    line.push_str(" (off)");
                }
                line
            })
            .collect()
    }

    #[test]
    fn the_menu_holds_paste_last_and_speech_models_without_language() {
        let mut ultra = model(
            "parakeet-ultra",
            "Parakeet Ultra",
            &["en", "fr", "de"],
            true,
        );
        ultra.recommended = true;
        let models = [
            ultra,
            model("whisper-tiny", "Whisper Tiny", &["en"], true),
            model("whisper-large", "Whisper Large", &["en"], false),
        ];
        let chosen = preferences(None, Some("fr"));
        let menu = entries(&Inputs {
            busy: false,
            has_last: true,
            models: &models,
            preferences: Some(&chosen),
        });
        assert_eq!(
            shown(&menu),
            [
                "Paste Last",
                "Speech Model >",
                "model/[x] Parakeet Ultra",
                "model/[ ] Whisper Tiny",
            ]
        );
        assert_eq!(menu[0].id, "paste-last");
        assert_eq!(menu[2].id, "model:parakeet-ultra");
        assert!(
            !shown(&menu)
                .iter()
                .any(|line| line.to_lowercase().contains("language"))
        );
    }

    #[test]
    fn paste_last_is_off_until_there_is_one() {
        let menu = entries(&Inputs {
            busy: false,
            has_last: false,
            models: &[],
            preferences: None,
        });
        assert_eq!(shown(&menu), ["Paste Last (off)", "Speech Model > (off)"]);
    }

    #[test]
    fn while_you_dictate_the_menu_offers_cancel() {
        let models = [model("whisper-tiny", "Whisper Tiny", &["en", "fr"], true)];
        let menu = entries(&Inputs {
            busy: true,
            has_last: true,
            models: &models,
            preferences: None,
        });
        assert_eq!(shown(&menu), ["Cancel Dictation", "Paste Last"]);
    }

    #[test]
    fn the_chosen_model_wins_then_the_recommended_one() {
        let mut recommended = model("b", "B", &["en"], true);
        recommended.recommended = true;
        let models = [
            model("a", "A", &["en"], true),
            recommended,
            model("c", "C", &["en"], false),
        ];
        let pick = |chosen: Option<&str>| {
            let preferences = preferences(chosen, None);
            active_model(&models, Some(&preferences)).map(|model| model.id.clone())
        };
        assert_eq!(pick(Some("a")).as_deref(), Some("a"));
        assert_eq!(pick(None).as_deref(), Some("b"));
        // A chosen model that isn't downloaded falls back.
        assert_eq!(pick(Some("c")).as_deref(), Some("b"));
        assert_eq!(
            active_model(&models[..1], None).map(|model| model.id.as_str()),
            Some("a")
        );
    }

    #[test]
    fn menu_labels_localize_to_french_and_spanish() {
        let models = [model("whisper", "Whisper", &["en", "fr"], true)];
        let chosen = preferences(None, Some("fr"));
        let fr = super::entries_in(
            &Inputs {
                busy: false,
                has_last: true,
                models: &models,
                preferences: Some(&chosen),
            },
            super::Lang::Fr,
        );
        assert_eq!(fr[0].label, "Coller la dernière dictée");
        assert_eq!(fr[1].label, "Modèle vocal");
        assert!(!fr.iter().any(|entry| entry.label.contains("Langue")));

        let es_idle = super::entries_in(
            &Inputs {
                busy: false,
                has_last: true,
                models: &models,
                preferences: Some(&chosen),
            },
            super::Lang::Es,
        );
        assert_eq!(es_idle[0].label, "Pegar último dictado");
        assert_eq!(es_idle[1].label, "Modelo de voz");
        assert!(!es_idle.iter().any(|entry| entry.label.contains("Idioma")));

        let es = super::entries_in(
            &Inputs {
                busy: true,
                has_last: true,
                models: &models,
                preferences: Some(&chosen),
            },
            super::Lang::Es,
        );
        assert_eq!(es[0].label, "Cancelar dictado");
        assert_eq!(es[1].label, "Pegar último dictado");
    }
}

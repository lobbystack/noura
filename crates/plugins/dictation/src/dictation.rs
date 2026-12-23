//! What Dictation does with each event: the shortcut starts and stops a
//! recording, a finished recording becomes text with your custom words
//! applied and goes into the focused app, and the menu and the settings
//! page answer your choices. Everything goes through [`Host`], so the
//! tests drive it with a fake kernel.

use plugin_sdk::{
    Event, Node, Value, View,
    locale::{self, Lang},
    menu_bar::Entry,
    recording_signals::{Outcome, Signals},
    speech::{Channel, Recording, RecordingState},
};

use crate::{
    activation::{Activation, Effect, Mode},
    host::{Host, ReadError, WriteError},
    menu,
    settings::{Change, Indicator, PasteMethod, Settings},
    words,
};

/// The shortcut the manifest declares.
pub(crate) const SHORTCUT: &str = "dictation";

/// The notification that says why a recording didn't start, as when no
/// model is downloaded.
pub(crate) const START_FAILED: &str = "start-failed";
/// The notification that says why a recording you stopped didn't paste.
pub(crate) const FINISH_FAILED: &str = "finish-failed";
const OPEN_SETTINGS: &str = "open-settings";

const ACTIVATION: &str = "activation";
/// The button that opens Settings > Speech, where you record the keys.
const CHANGE_KEYS: &str = "change-keys";
const PASTE: &str = "paste";
const INDICATOR: &str = "indicator";
const SOUNDS: &str = "sounds";
const ADD_WORD: &str = "add-word";
const WORD: &str = "word";
const REMOVE_PREFIX: &str = "remove-";

/// What Dictation keeps between calls.
pub(crate) struct Dictation {
    activation: Activation,
    /// The recording the shortcut started, until its text is in.
    recording: Option<String>,
    /// Noura knows this recording goes on with the keys up.
    told_hands_free: bool,
    /// Noura knows the next recording waits.
    told_next: bool,
    /// The menu entries Noura shows now.
    menu: Option<Vec<Entry>>,
    /// The custom words as the settings page drew them, by row.
    drawn_words: Vec<String>,
    /// What you typed in the word field, kept when it couldn't be added.
    typed: String,
    /// Why the last change on the settings page didn't go in.
    problem: Option<String>,
    /// The start-failed notification may still show.
    notified: bool,
    /// The finish-failed notification may still show.
    notified_finish: bool,
}

impl Dictation {
    pub(crate) const fn new() -> Self {
        Self {
            activation: Activation::new(),
            recording: None,
            told_hands_free: false,
            told_next: false,
            menu: None,
            drawn_words: Vec::new(),
            typed: String::new(),
            problem: None,
            notified: false,
            notified_finish: false,
        }
    }

    fn settings(host: &impl Host) -> Settings {
        host.read_settings()
            .ok()
            .flatten()
            .map(|stored| stored.settings)
            .unwrap_or_default()
    }

    /// The shortcut went down, or came up, at `at_ms` on Noura's clock.
    pub(crate) fn shortcut(&mut self, host: &impl Host, pressed: bool, at_ms: u64) {
        let mode = Self::settings(host).activation;
        let now = i64::try_from(at_ms).unwrap_or(i64::MAX);
        let effect = if pressed {
            self.activation.press(mode, now)
        } else {
            self.activation.release(mode, now)
        };
        self.run(host, effect);
        let Some(id) = &self.recording else {
            return;
        };
        if self.activation.is_hands_free() && !self.told_hands_free {
            host.hands_free(id);
            self.told_hands_free = true;
        }
        let next = self.activation.next_waits();
        if next != self.told_next {
            host.next_waiting(id, next);
            self.told_next = next;
        }
    }

    fn run(&mut self, host: &impl Host, effect: Option<Effect>) {
        match effect {
            Some(Effect::Start) => match host.start(Self::settings(host).signals()) {
                Ok(id) => {
                    self.told_next = false;
                    self.told_hands_free = self.activation.is_hands_free();
                    if self.told_hands_free {
                        host.hands_free(&id);
                    }
                    if std::mem::take(&mut self.notified) {
                        host.withdraw(START_FAILED);
                    }
                    if std::mem::take(&mut self.notified_finish) {
                        host.withdraw(FINISH_FAILED);
                    }
                    self.recording = Some(id);
                }
                Err(why) => {
                    let lang = locale::lang();
                    // The indicator says it can't record. A notification
                    // says why, and opens Settings > Speech.
                    host.notify(
                        START_FAILED,
                        lang.pick(
                            "Dictation didn't start",
                            "La dictée n'a pas démarré",
                            "Dictado no pudo iniciar",
                        ),
                        &why,
                        &[(
                            OPEN_SETTINGS,
                            lang.pick("Open Settings", "Ouvrir les réglages", "Abrir ajustes"),
                        )],
                    );
                    self.notified = true;
                    self.activation.start_failed();
                }
            },
            Some(Effect::Stop) => {
                let stopped = self.recording.as_deref().map(|id| host.stop(id));
                // A recording that is gone can't finish: end it here.
                if !matches!(stopped, Some(Ok(()))) {
                    self.end(host);
                }
            }
            None => {}
        }
    }

    /// You chose the notification `id`, or its action `action`.
    pub(crate) fn notification_chosen(&mut self, host: &impl Host, id: &str) {
        if id == START_FAILED {
            host.open_speech_settings();
        }
    }

    /// The recording `id` changed state.
    pub(crate) fn recording_changed(&mut self, host: &impl Host, id: &str) {
        if self.recording.as_deref() != Some(id) {
            // Left from before the plugin started again: let it go.
            if host.read(id).is_some_and(|recording| ended(&recording)) {
                host.forget(id);
            }
            return;
        }
        let Some(recording) = host.read(id) else {
            self.end(host);
            return;
        };
        match recording.state {
            RecordingState::Recording | RecordingState::Finishing => {}
            RecordingState::Finished => {
                let settings = Self::settings(host);
                let text = words::finish(&said(&recording), &settings.words);
                let mut outcome = Outcome::NothingHeard;
                if !text.is_empty() {
                    outcome = Outcome::Done;
                    // Remembered first, so Copy Last Dictation has it
                    // when the paste fails.
                    host.remember(&text);
                    if let Err(why) = host.paste(&text, settings.paste.method()) {
                        let title = locale::lang().pick(
                            "Dictation didn't paste",
                            "La dictée n'a pas pu coller",
                            "Dictado no pudo pegar",
                        );
                        self.finish_failed(host, title, &why);
                        outcome = Outcome::NotPasted;
                    }
                }
                host.outcome(id, outcome);
                self.end(host);
            }
            RecordingState::Failed => {
                let lang = locale::lang();
                // What it heard before failing stays for Copy Last
                // Dictation, but goes into no app.
                let settings = Self::settings(host);
                let text = words::finish(&said(&recording), &settings.words);
                if !text.is_empty() {
                    host.remember(&text);
                }
                let why = recording
                    .failure
                    .as_deref()
                    .filter(|why| !why.trim().is_empty())
                    .unwrap_or_else(|| {
                        lang.pick(
                            "Noura couldn't turn your speech into text. Try again.",
                            "Noura n'a pas pu transcrire votre voix. Réessayez.",
                            "Noura no pudo convertir tu voz en texto. Inténtalo de nuevo.",
                        )
                    });
                self.finish_failed(
                    host,
                    lang.pick(
                        "Dictation didn't finish",
                        "La dictée n'a pas pu se terminer",
                        "Dictado no pudo terminar",
                    ),
                    why,
                );
                self.end(host);
            }
            RecordingState::Cancelled => self.end(host),
        }
    }

    /// Say why the recording you stopped didn't go into the app.
    fn finish_failed(&mut self, host: &impl Host, title: &str, why: &str) {
        host.notify(FINISH_FAILED, title, why, &[]);
        self.notified_finish = true;
    }

    /// The recording is over: forget it, and start the next one if a
    /// press came meanwhile.
    fn end(&mut self, host: &impl Host) {
        if let Some(id) = self.recording.take() {
            host.forget(&id);
        }
        let next = self.activation.finished();
        self.run(host, next);
    }

    /// You chose the menu entry `id`.
    pub(crate) fn menu_chosen(&mut self, host: &impl Host, id: &str) {
        if id == menu::COPY_LAST {
            if let Some(text) = host.last_dictation() {
                host.copy(&text);
            }
        } else if id == menu::CANCEL {
            if let Some(recording) = self.recording.take() {
                host.cancel(&recording);
                host.forget(&recording);
            }
            self.activation.cancelled();
        } else if let Some(model) = id.strip_prefix(menu::MODEL_PREFIX) {
            if let Some(mut preferences) = host.preferences() {
                preferences.model = Some(model.to_owned());
                host.set_preferences(&preferences);
            }
        } else if let Some(language) = id.strip_prefix(menu::LANGUAGE_PREFIX)
            && let Some(mut preferences) = host.preferences()
        {
            preferences.language = (id != menu::DEFAULT_LANGUAGE).then(|| language.to_owned());
            host.set_preferences(&preferences);
        }
    }

    /// Show the menu as it should be now, if it changed.
    pub(crate) fn refresh_menu(&mut self, host: &impl Host) {
        let models = host.models();
        let preferences = host.preferences();
        let entries = menu::entries(&menu::Inputs {
            busy: self.activation.is_busy(),
            has_last: host.last_dictation().is_some(),
            models: &models,
            preferences: preferences.as_ref(),
        });
        if !self
            .menu
            .as_ref()
            .is_some_and(|shown| menu::same(shown, &entries))
        {
            host.set_menu(&entries);
            self.menu = Some(entries);
        }
    }

    /// The settings page.
    pub(crate) fn render_settings(&mut self, host: &impl Host) -> Vec<Node> {
        let lang = locale::lang();
        let settings = Self::settings(host);
        let mut view = View::panel("root", Some(lang.pick("Dictation", "Dictée", "Dictado")));
        let modes: Vec<(&str, &str)> = Mode::ALL
            .iter()
            .map(|(mode, value, _)| (*value, mode.label(lang)))
            .collect();
        view.choice_input(
            View::ROOT,
            ACTIVATION,
            lang.pick("Shortcut", "Raccourci", "Atajo"),
            &modes,
            Some(settings.activation.value()),
        );
        view.button(
            View::ROOT,
            CHANGE_KEYS,
            lang.pick("Change keys", "Modifier les touches", "Cambiar teclas"),
        );
        let methods: Vec<(&str, &str)> = PasteMethod::ALL
            .iter()
            .map(|(method, value, _)| (*value, method.label(lang)))
            .collect();
        view.choice_input(
            View::ROOT,
            PASTE,
            lang.pick("Paste with", "Coller avec", "Pegar con"),
            &methods,
            Some(settings.paste.value()),
        );
        let indicator = lang.pick("Indicator", "Indicateur", "Indicador");
        if host.indicator_available() {
            let positions: Vec<(&str, &str)> = Indicator::ALL
                .iter()
                .map(|indicator| (indicator.value(), indicator.label(lang)))
                .collect();
            view.choice_input(
                View::ROOT,
                INDICATOR,
                indicator,
                &positions,
                Some(settings.indicator.value()),
            );
        } else {
            view.text(
                View::ROOT,
                INDICATOR,
                lang.pick(
                    "The indicator can't show on this desktop.",
                    "L'indicateur ne peut pas s'afficher sur ce bureau.",
                    "El indicador no se puede mostrar en este escritorio.",
                ),
            );
        }
        view.input(
            View::ROOT,
            SOUNDS,
            lang.pick("Sounds", "Sons", "Sonidos"),
            Value::Checkbox(settings.sounds),
        );

        view.section_heading(
            View::ROOT,
            "words-heading",
            lang.pick(
                "Custom Words",
                "Mots personnalisés",
                "Palabras personalizadas",
            ),
            None,
        );
        if !settings.words.is_empty() {
            let list = view.list(
                View::ROOT,
                "words",
                lang.pick(
                    "Custom words",
                    "Mots personnalisés",
                    "Palabras personalizadas",
                ),
            );
            for (index, word) in settings.words.iter().enumerate() {
                let row = view.item(list, &format!("word-{index}"), word, None);
                let actions = match lang {
                    Lang::En => format!("Actions for {word}"),
                    Lang::Fr => format!("Actions pour {word}"),
                    Lang::Es => format!("Acciones para {word}"),
                };
                let menu = view.menu(row, &format!("word-{index}-menu"), &actions);
                view.menu_item(
                    menu,
                    &format!("{REMOVE_PREFIX}{index}"),
                    lang.pick("Remove", "Retirer", "Quitar"),
                    true,
                );
            }
        }
        let form = view.form(
            View::ROOT,
            ADD_WORD,
            lang.pick(
                "New custom word",
                "Nouveau mot personnalisé",
                "Nueva palabra personalizada",
            ),
            lang.pick("Add", "Ajouter", "Agregar"),
        );
        view.input(
            form,
            WORD,
            lang.pick("Word", "Mot", "Palabra"),
            Value::Text(self.typed.clone()),
        );
        view.require(form, WORD);
        if let Some(problem) = &self.problem {
            view.text(View::ROOT, "problem", problem);
        }
        self.drawn_words = settings.words;
        view.into_nodes()
    }

    /// Something happened on the settings page.
    pub(crate) fn settings_event(&mut self, host: &impl Host, event: Event) {
        let change = match event {
            Event::Pressed(node) if node == CHANGE_KEYS => {
                host.open_speech_settings();
                return;
            }
            Event::Changed(field) if field.node == WORD => {
                if let Value::Text(text) = field.value {
                    self.typed = text;
                }
                return;
            }
            Event::Changed(field) if field.node == ACTIVATION => match field.value {
                Value::Choice(Some(value)) => Mode::from_value(&value).map(Change::Activation),
                _ => None,
            },
            Event::Changed(field) if field.node == PASTE => match field.value {
                Value::Choice(Some(value)) => PasteMethod::from_value(&value).map(Change::Paste),
                _ => None,
            },
            Event::Changed(field) if field.node == INDICATOR => match field.value {
                Value::Choice(Some(value)) => Indicator::from_value(&value).map(Change::Indicator),
                _ => None,
            },
            Event::Changed(field) if field.node == SOUNDS => match field.value {
                Value::Checkbox(on) => Some(Change::Sounds(on)),
                _ => None,
            },
            Event::Submitted(submission) if submission.node == ADD_WORD => submission
                .fields
                .into_iter()
                .find(|field| field.node == WORD)
                .and_then(|field| match field.value {
                    Value::Text(text) => Some(Change::AddWord(text)),
                    _ => None,
                }),
            Event::Chosen(node) => node
                .strip_prefix(REMOVE_PREFIX)
                .and_then(|index| index.parse::<usize>().ok())
                .and_then(|index| self.drawn_words.get(index))
                .map(|word| Change::RemoveWord(word.clone())),
            _ => None,
        };
        let Some(change) = change else {
            return;
        };
        let adding = matches!(change, Change::AddWord(_));
        match save(host, &change) {
            Ok(()) => {
                self.problem = None;
                if adding {
                    self.typed.clear();
                }
                if let Some(signals) = preview(&change) {
                    host.preview(signals);
                }
            }
            Err(problem) => {
                if let Change::AddWord(word) = change {
                    self.typed = word;
                }
                self.problem = Some(problem);
            }
        }
    }
}

/// What to show or play so you see or hear `change`.
fn preview(change: &Change) -> Option<Signals> {
    match change {
        Change::Indicator(indicator) => Some(Signals {
            indicator: Some(indicator.position()?),
            sounds: false,
        }),
        Change::Sounds(true) => Some(Signals {
            indicator: None,
            sounds: true,
        }),
        _ => None,
    }
}

/// Save `change` to this device's settings. Settings that changed
/// meanwhile, as in another app, are read again and the change made to
/// what they hold now. Settings Noura can't read stay as they are.
fn save(host: &impl Host, change: &Change) -> Result<(), String> {
    let lang = locale::lang();
    let failed = lang.pick(
        "Dictation couldn't save the change. Try again.",
        "La dictée n'a pas pu enregistrer la modification. Réessayez.",
        "Dictado no pudo guardar el cambio. Inténtalo de nuevo.",
    );
    for _ in 0..3 {
        let stored = host.read_settings().map_err(|error| match error {
            ReadError::Invalid(problem) => match lang {
                Lang::En => format!("Dictation can't read its settings: {problem}"),
                Lang::Fr => format!("La dictée ne peut pas lire ses réglages : {problem}"),
                Lang::Es => format!("Dictado no puede leer sus ajustes: {problem}"),
            },
            ReadError::Failed => failed.to_owned(),
        })?;
        let current = stored
            .as_ref()
            .map(|stored| stored.settings.clone())
            .unwrap_or_default();
        let changed = change.apply(&current)?;
        if changed == current && stored.is_some() {
            return Ok(());
        }
        match host.write_settings(stored.as_ref(), &changed) {
            Ok(()) => return Ok(()),
            Err(WriteError::Changed) => {}
            Err(WriteError::Failed) => return Err(failed.to_owned()),
        }
    }
    Err(failed.to_owned())
}

fn ended(recording: &Recording) -> bool {
    matches!(
        recording.state,
        RecordingState::Finished | RecordingState::Failed | RecordingState::Cancelled
    )
}

/// What you said, in time order.
fn said(recording: &Recording) -> String {
    recording
        .segments
        .iter()
        .filter(|segment| segment.channel == Channel::Me)
        .map(|segment| segment.text.trim())
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests;

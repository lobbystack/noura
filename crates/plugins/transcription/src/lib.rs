//! The Transcription plugin. It records a meeting through the kernel's
//! speech, writes its Transcript, adds a Summary below your notes with
//! your AI provider, and creates a task through Tasks for each action
//! item, linked back to the Transcription by its `source`.
//!
//! A Transcription is a folder, `Meetings/<title>/` or the chosen
//! project's folder, holding `<title>.md`, the `transcription` object
//! with your notes, and `Transcript.md`, a `transcript` object with one
//! paragraph per speaker turn. A recording starts from the top of a
//! Transcription's note, the command palette, the `transcription` shortcut,
//! the menu bar, or the menu bar item that shows while another app uses
//! the microphone. Nothing records by itself.
//!
//! Where this plugin settles something the spec leaves open, it follows
//! anarlog: the `enhance` prompt templates, the Summary's length policy
//! and the `language` setting. See `docs/provenance/anarlog.md`.
//!
//! Build it with `crates/plugin-sdk/build-plugins.sh`, then install the
//! folder holding `plugin.toml` and the built `transcription_plugin.wasm`.

mod jinja;
mod length;
mod meeting;
mod notes;
mod panel;
mod prompt;
mod record;
mod settings;
mod summarize;
mod turns;
mod types;

use std::{collections::BTreeMap, sync::Mutex};

use plugin_sdk::{
    Command, Error, Event, KernelEvent, Node, ObjectType, Plugin,
    locale::{self, Lang},
    navigation,
};

use types::{TRANSCRIPT, TRANSCRIPT_SCHEMA, TRANSCRIPTION, TRANSCRIPTION_SCHEMA};

/// Where a Summary stands, for the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SummaryStatus {
    /// The Summary is in the body. `tasks` says why no tasks came, when
    /// they didn't.
    Done {
        tasks: Option<String>,
    },
    /// You have no AI provider, so Summarize waits for one.
    NoProvider,
    Failed(String),
}

/// A recording in progress, and the Transcription it writes.
#[derive(Debug, Clone)]
pub(crate) struct Active {
    pub(crate) recording: String,
    pub(crate) object: String,
    /// When it started, in RFC 3339 with this device's offset.
    pub(crate) start: String,
    /// You stopped it, and Noura is transcribing what's left.
    pub(crate) stopping: bool,
}

/// What the plugin keeps between calls. Everything durable is in files.
pub(crate) struct State {
    pub(crate) active: Option<Active>,
    /// Another app uses the microphone, so the menu offers a recording.
    pub(crate) offer: bool,
    /// The last problem of each Transcription, by its ID.
    pub(crate) problems: BTreeMap<String, String>,
    /// The last Summary of each Transcription this session.
    pub(crate) summaries: BTreeMap<String, SummaryStatus>,
    /// The project the AI suggested for a Transcription without one, as
    /// its ID and title.
    pub(crate) suggestions: BTreeMap<String, (String, String)>,
    /// The menu bar entries last set, so an unchanged menu isn't set
    /// again.
    pub(crate) menu: Option<Vec<String>>,
}

static STATE: Mutex<State> = Mutex::new(State {
    active: None,
    offer: false,
    problems: BTreeMap::new(),
    summaries: BTreeMap::new(),
    suggestions: BTreeMap::new(),
    menu: None,
});

pub(crate) fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|error| error.into_inner())
}

/// Why a file's `property` can't be used and how to fix it: with the
/// control that shows it, or in the file when none does.
pub(crate) fn invalid(property: &str, lang: Lang) -> String {
    let said = match property {
        "project" => lang.pick(
            "The project can't be read. Pick a new one.",
            "Le projet est illisible. Choisissez-en un autre.",
            "No se puede leer el proyecto. Elige otro.",
        ),
        "attendees" => lang.pick(
            "The attendees can't be read. Enter them again.",
            "La liste des participants est illisible. Saisissez-la à nouveau.",
            "No se puede leer la lista de participantes. Escríbela de nuevo.",
        ),
        _ => {
            return match lang {
                Lang::En => {
                    format!("\u{201c}{property}\u{201d} can't be read. Fix it in the file.")
                }
                Lang::Fr => format!(
                    "«\u{a0}{property}\u{a0}» est illisible. Corrigez cette valeur dans le fichier."
                ),
                Lang::Es => {
                    format!("No se puede leer «{property}». Corrígelo en el archivo.")
                }
            };
        }
    };
    said.to_owned()
}

/// What a host error means, in words.
pub(crate) fn reason(error: &Error) -> String {
    let lang = locale::lang();
    match error {
        Error::Failed(message) | Error::NetworkRefused(message) => message.clone(),
        Error::RevisionConflict(_) => lang
            .pick(
                "it changed elsewhere. Try again.",
                "il a été modifié ailleurs. Réessayez.",
                "cambió en otro lugar. Inténtalo de nuevo.",
            )
            .to_owned(),
        Error::NotFound(_) => lang
            .pick("it no longer exists.", "il n'existe plus.", "ya no existe.")
            .to_owned(),
        Error::AlreadyExists(path) => match lang {
            Lang::En => format!("{path} already exists."),
            Lang::Fr => format!("{path} existe déjà."),
            Lang::Es => format!("{path} ya existe."),
        },
        Error::IdentityConflict(_) => lang
            .pick(
                "two files hold its ID.",
                "deux fichiers portent son identifiant.",
                "dos archivos tienen su ID.",
            )
            .to_owned(),
        Error::InvalidProperty(problem) => invalid(&problem.property, lang),
        Error::CapabilityNotDeclared(_) => lang
            .pick(
                "a permission is off. Check Settings > Plugins > Transcription.",
                "il manque une autorisation. Vérifiez Réglages > Extensions > Transcription.",
                "falta un permiso. Revisa Ajustes > Complementos > Transcripción.",
            )
            .to_owned(),
        Error::TargetNotDeclared(target) | Error::TargetUnavailable(target) => match lang {
            Lang::En => format!("{target} isn't available. Turn it on in Settings."),
            Lang::Fr => format!("{target} n'est pas disponible. Activez-le dans les Réglages."),
            Lang::Es => format!("{target} no está disponible. Actívalo en Ajustes."),
        },
        Error::Busy(plugin) => match lang {
            Lang::En => format!("{plugin} is busy. Try again."),
            Lang::Fr => format!("{plugin} est occupé. Réessayez."),
            Lang::Es => format!("{plugin} está ocupado. Inténtalo de nuevo."),
        },
        Error::InvalidPath(path) => match lang {
            Lang::En => format!("{path} isn't a path Noura writes."),
            Lang::Fr => format!("{path} n'est pas un chemin autorisé par Noura."),
            Lang::Es => format!("{path} no es una ruta válida para Noura."),
        },
        Error::UnsupportedPath => lang
            .pick(
                "a file name can't be read.",
                "un nom de fichier est illisible.",
                "no se puede leer un nombre de archivo.",
            )
            .to_owned(),
    }
}

struct Transcription;

impl Plugin for Transcription {
    fn object_types() -> Vec<ObjectType> {
        // Noura calls this first, when the plugin starts, so the menu
        // bar's Start Transcription shows from then on.
        record::refresh_menu();
        [
            (TRANSCRIPTION, TRANSCRIPTION_SCHEMA),
            (TRANSCRIPT, TRANSCRIPT_SCHEMA),
        ]
        .into_iter()
        .map(|(name, schema)| ObjectType {
            name: name.into(),
            schema: schema.into(),
        })
        .collect()
    }

    fn render_panel(object: String) -> Vec<Node> {
        panel::render(&object)
    }

    fn handle_panel_event(object: String, event: Event) {
        panel::handle(&object, event);
    }

    fn settings_page() -> Option<String> {
        Some(
            locale::lang()
                .pick("Transcription", "Transcription", "Transcripción")
                .into(),
        )
    }

    fn render_settings() -> Vec<Node> {
        settings::render()
    }

    fn handle_settings_event(event: Event) {
        settings::handle(event);
    }

    fn commands() -> Vec<Command> {
        let lang = locale::lang();
        let palette = |id: &str, title: &str| Command {
            id: id.into(),
            title: title.into(),
            palette: true,
            plugins: false,
        };
        let mut commands = vec![palette(
            "new-transcription",
            lang.pick(
                "New Transcription",
                "Nouvelle transcription",
                "Nueva transcripción",
            ),
        )];
        if state()
            .active
            .as_ref()
            .is_some_and(|active| !active.stopping)
        {
            commands.push(palette(
                "stop-transcription",
                lang.pick(
                    "Stop Transcription",
                    "Arrêter la transcription",
                    "Detener transcripción",
                ),
            ));
        }
        commands
    }

    fn run_command(id: String, _input: String) -> Result<String, String> {
        match id.as_str() {
            "new-transcription" => record::start_new().map(|_| String::new()),
            "stop-transcription" => record::stop().map(|()| String::new()),
            _ => Err(match locale::lang() {
                Lang::En => format!("Transcription has no command {id}."),
                Lang::Fr => format!("Transcription n'a aucune commande {id}."),
                Lang::Es => format!("Transcripción no tiene el comando {id}."),
            }),
        }
    }

    fn handle_kernel_event(event: KernelEvent) {
        record::handle_kernel_event(event);
    }
}

/// Open the object `id` in a tab of its own, as after you made it.
pub(crate) fn open(id: &str) {
    let _ = navigation::open_object(id, navigation::Placement::NewTab);
}

plugin_sdk::export!(Transcription);

#[cfg(test)]
mod tests {
    use plugin_sdk::locale::Lang;

    use super::invalid;

    #[test]
    fn an_invalid_value_names_its_field_and_what_to_do() {
        assert_eq!(
            invalid("attendees", Lang::En),
            "The attendees can't be read. Enter them again."
        );
        assert_eq!(
            invalid("attendees", Lang::Fr),
            "La liste des participants est illisible. Saisissez-la à nouveau."
        );
        assert_eq!(
            invalid("attendees", Lang::Es),
            "No se puede leer la lista de participantes. Escríbela de nuevo."
        );
        // No control shows it, so the file is where to fix it.
        assert_eq!(
            invalid("created", Lang::En),
            "\u{201c}created\u{201d} can't be read. Fix it in the file."
        );
    }
}

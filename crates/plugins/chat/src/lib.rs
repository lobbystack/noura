//! The Chat plugin. It registers the `chat` and `chat-message` object
//! types and adds the Chat page for interactive conversations with the
//! providers set up in Settings. The sidebar lists plain chats (with
//! Rename, Keep until I delete it, and Remove after 30 days) and New chat.
//! Noura runs every answer and tool call in the kernel (ADR 0010); the
//! plugin only sends your messages and draws the thread.
//!
//! Build it with `crates/plugin-sdk/build-plugins.sh`, then install the
//! folder holding `plugin.toml` and the built `chat_plugin.wasm`.

mod failures;
mod look;
mod model;
mod page;
mod run;
mod schemas;
mod sidebar;
mod sources;
mod steps;

use std::{collections::BTreeMap, sync::Mutex};

use plugin_sdk::{
    Command, Error, Event, KernelEvent, Node, ObjectType, Page, Plugin, View,
    locale::{self, Lang},
    navigation, objects,
};

use schemas::{CHAT, CHAT_MESSAGE, CHAT_MESSAGE_SCHEMA, CHAT_SCHEMA};

/// The Chat page.
const PAGE: &str = "chat";

/// What the Chat page remembers between calls.
struct State {
    /// The plain chat shown on the page: none for the latest, or a new
    /// chat when `new_chat` is true (created on first send).
    chat: Option<String>,
    new_chat: bool,
    /// The run of the last message sent in each chat, by chat ID.
    runs: BTreeMap<String, String>,
    /// Text restored to a message box after a send didn't go out, by the
    /// box it goes in.
    drafts: BTreeMap<String, String>,
    /// How many new chats were started, which names the next one's box.
    started: u32,
    /// The box of each chat started here, by chat ID: a new chat keeps the
    /// box it was started in, with what you wrote there since.
    boxes: BTreeMap<String, String>,
    /// Messages Noura hasn't written yet, by run ID, restored if the run
    /// ends before writing them.
    unsent: BTreeMap<String, String>,
    /// Why the last action in the thread failed.
    notice: Option<String>,
    /// The chat being renamed in the sidebar and its revision.
    renaming: Option<(String, String)>,
    /// Why the last sidebar action failed.
    sidebar_notice: Option<String>,
    /// Choices of the pending question, by button node ID.
    choices: BTreeMap<String, String>,
    /// The run opened in the run view, if any.
    run: Option<String>,
    /// The run whose page is open and which has a message of yours waiting,
    /// with its chat.
    follows: Option<(String, String)>,
}

static STATE: Mutex<State> = Mutex::new(State {
    chat: None,
    new_chat: false,
    runs: BTreeMap::new(),
    drafts: BTreeMap::new(),
    started: 0,
    boxes: BTreeMap::new(),
    unsent: BTreeMap::new(),
    notice: None,
    renaming: None,
    sidebar_notice: None,
    choices: BTreeMap::new(),
    run: None,
    follows: None,
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|error| error.into_inner())
}

struct ChatPlugin;

impl Plugin for ChatPlugin {
    fn object_types() -> Vec<ObjectType> {
        vec![
            ObjectType {
                name: CHAT.into(),
                schema: CHAT_SCHEMA.into(),
            },
            ObjectType {
                name: CHAT_MESSAGE.into(),
                schema: CHAT_MESSAGE_SCHEMA.into(),
            },
        ]
    }

    fn pages() -> Vec<Page> {
        vec![Page {
            id: PAGE.into(),
            title: "Chat".into(),
        }]
    }

    fn render(_page: String) -> Vec<Node> {
        let mut state = state();
        page::render(&mut state)
    }

    fn sidebar(_page: String) -> Vec<Node> {
        sidebar::sidebar(&state())
    }

    fn handle_event(_page: String, event: Event) {
        page::handle(&mut state(), event);
    }

    fn commands() -> Vec<Command> {
        let lang = locale::lang();
        vec![Command {
            id: "new-chat".into(),
            title: lang.pick("New chat", "Nouveau chat", "Nuevo chat").into(),
            palette: true,
            plugins: false,
        }]
    }

    fn run_command(id: String, _input: String) -> Result<String, String> {
        let lang = locale::lang();
        match id.as_str() {
            "new-chat" => {
                {
                    let mut state = state();
                    state.chat = None;
                    state.new_chat = true;
                    state.notice = None;
                    state.renaming = None;
                    state.run = None;
                }
                navigation::open_page(PAGE).map_err(|error| reason(&error))?;
                Ok(String::new())
            }
            _ => Err(match lang {
                Lang::En => format!("Chat has no command {id}."),
                Lang::Fr => format!("Chat n'a aucune commande {id}."),
                Lang::Es => format!("Chat no tiene el comando {id}."),
            }),
        }
    }

    fn render_panel(object: String) -> Vec<Node> {
        let lang = locale::lang();
        let mut view = View::panel("chat-panel", Some("Chat"));
        match chat_of(&object) {
            Some(_) => {
                view.button(
                    View::ROOT,
                    "open-chat",
                    lang.pick("Open chat", "Ouvrir le chat", "Abrir chat"),
                );
            }
            None => {
                view.text(
                    View::ROOT,
                    "where",
                    lang.pick("Chat not found", "Chat introuvable", "Chat no encontrado"),
                );
            }
        }
        view.into_nodes()
    }

    fn handle_kernel_event(event: KernelEvent) {
        if let KernelEvent::RunOpened(opening) = event
            && opening.orb == look::DEFAULT_ORB
        {
            let mut state = state();
            page::open_chat(&mut state, &opening.chat);
            state.run = Some(opening.run);
            state.notice = None;
        }
    }

    fn handle_panel_event(object: String, event: Event) {
        if !matches!(&event, Event::Pressed(node) if node == "open-chat") {
            return;
        }
        let Some(chat) = chat_of(&object) else {
            return;
        };
        let opened = navigation::open_page(PAGE);
        let mut state = state();
        page::open_chat(&mut state, &chat);
        state.notice = opened.err().map(|error| reason(&error));
    }
}

/// The chat an object belongs to: a chat itself, or a message's chat.
fn chat_of(object: &str) -> Option<String> {
    if object.starts_with("chat_") {
        return Some(object.to_owned());
    }
    let message = objects::get(object).ok()?;
    let properties: serde_json::Value = serde_json::from_str(&message.properties).ok()?;
    properties
        .get("chat_id")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

/// Why a call to the host failed, in words for the page.
fn reason(error: &Error) -> String {
    let lang = locale::lang();
    match error {
        Error::CapabilityNotDeclared(capability) => match lang {
            Lang::En => format!("The Chat plugin isn't allowed the {capability} capability."),
            Lang::Fr => {
                format!("L'extension Chat ne dispose pas de l'autorisation {capability}.")
            }
            Lang::Es => format!("El complemento Chat no tiene el permiso {capability}."),
        },
        Error::NotFound(_) => lang
            .pick(
                "Noura can't find it.",
                "Noura ne trouve pas cet élément.",
                "Noura no lo encuentra.",
            )
            .to_owned(),
        Error::RevisionConflict(_) => lang
            .pick(
                "The chat changed elsewhere. Showing the latest version.",
                "Le chat a été modifié ailleurs. Affichage de la dernière version.",
                "El chat cambió en otro lugar. Mostrando la última versión.",
            )
            .to_owned(),
        Error::InvalidProperty(problem) => match problem.property.as_str() {
            "model" => lang
                .pick(
                    "Noura can't use that model name.",
                    "Noura ne peut pas utiliser ce nom de modèle.",
                    "Noura no puede usar ese nombre de modelo.",
                )
                .to_owned(),
            property => match lang {
                Lang::En => format!("The chat's {property} isn't valid."),
                Lang::Fr => format!("La propriété {property} du chat n'est pas valide."),
                Lang::Es => format!("La propiedad {property} del chat no es válida."),
            },
        },
        Error::IdentityConflict(_) => lang
            .pick(
                "This chat is in more than one file, as after a copy in another app, so it takes no messages until you remove the copy.",
                "Ce chat apparaît dans plusieurs fichiers, comme après une copie dans une autre application. Supprimez le doublon pour lui écrire.",
                "Este chat está en más de un archivo, como tras una copia en otra aplicación. Elimina el duplicado para enviarle mensajes.",
            )
            .to_owned(),
        Error::Failed(message) => message.clone(),
        _ => lang
            .pick(
                "Noura couldn't do that.",
                "Noura n'a pas pu effectuer cette action.",
                "Noura no pudo hacer eso.",
            )
            .to_owned(),
    }
}

plugin_sdk::export!(ChatPlugin);

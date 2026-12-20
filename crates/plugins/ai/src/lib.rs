//! The AI plugin. It registers the `chat` and `chat-message` object types
//! with today's v1 fields, and the `orb` and `orb-run` types of Orbs, and
//! adds the Orbs page. The page opens on the selected Orb (defaulting to
//! the default Orb). The sidebar lists your Orbs, the default Orb first,
//! each with its avatar and a dot when it works, waits or failed, followed
//! by New orb, then the default Orb's plain chats under Chats, each with a
//! menu to rename it or have it removed after 30 days. Each Orb keeps one
//! thread: your messages and its answers, drawn as Markdown while they
//! stream in, its tool calls as quiet rows, and a box at the bottom to
//! write to it, with Stop while an answer comes in. The pill with the
//! Orb's name at the top opens its side panel: its name, the model it asks
//! and how hard that model reasons, its recent runs and its triggers.
//!
//! Noura runs every answer and its tool calls itself (ADR 0010): an Orb
//! runs the tools its file lists without asking, and a plain chat offers
//! the tools of the plugins on in the workspace and, while web search is
//! on, Noura's web tools, asking you about each call that may change the
//! workspace. Noura keeps the providers and their keys, and writes the
//! chat and Orb files; the plugin sends your message and draws, through
//! the host AI interface.
//!
//! Build it with `crates/plugin-sdk/build-plugins.sh`, then install the
//! folder holding `plugin.toml` and the built `ai_plugin.wasm`.

mod failures;
mod look;
mod page;
mod panel;
mod run;
mod schemas;
mod sidebar;
mod sources;
mod triggers;

use std::{collections::BTreeMap, sync::Mutex};

use plugin_sdk::{
    Command, Error, Event, KernelEvent, Node, ObjectType, Page, Plugin, View, navigation, objects,
};

use schemas::{
    CHAT, CHAT_MESSAGE, CHAT_MESSAGE_SCHEMA, CHAT_SCHEMA, ORB, ORB_RUN, ORB_RUN_SCHEMA, ORB_SCHEMA,
};

/// The AI page.
const PAGE: &str = "ai";

/// What the AI page shows, between calls.
struct State {
    /// The Orb the page shows, or none for the default Orb.
    orb: Option<String>,
    /// The default Orb's plain chat the page shows: none for its latest,
    /// or a new chat when `new_chat` says so, which the first message you
    /// send creates. `in_chats` distinguishes plain chats from the default
    /// Orb's own view.
    chat: Option<String>,
    new_chat: bool,
    in_chats: bool,
    /// Whether the Orb's side panel shows.
    panel: bool,
    /// Whether the custom Orb's panel shows the custom routine schedule field.
    routine_custom: bool,
    /// Initial schedule text when creating a new routine from the default Orb's panel.
    routine_schedule: Option<String>,
    /// The run of the last message you sent in each chat, by chat ID.
    runs: BTreeMap<String, String>,
    /// What the message box holds when it next draws: a message that
    /// didn't go out. The box empties itself when you send.
    draft: String,
    /// The message of each run Noura hasn't written to the chat yet, by
    /// run ID. It comes back to the message box when the run ends without
    /// writing it: you said no, stopped it while Noura asked, or the write
    /// failed.
    unsent: BTreeMap<String, String>,
    /// Why the last thing you did in the thread failed.
    notice: Option<String>,
    /// Why the last change in the side panel failed.
    panel_notice: Option<String>,
    /// The chat whose item shows as a field you rename it in, and the
    /// revision of its `chat.md` when you chose Rename.
    renaming: Option<(String, String)>,
    /// The Orb whose item shows as a field you rename it in, and the
    /// revision of its file when you chose Rename.
    renaming_orb: Option<(String, String)>,
    /// The page shows a field to name a new Orb under its header.
    naming: bool,
    /// Why the last Orb you named wasn't created.
    sidebar_notice: Option<String>,
    /// The choices of the question that waits in the open chat, by the
    /// node ID of each one's button.
    choices: BTreeMap<String, String>,
    /// The run the run view shows, or none while an Orb's Thread shows.
    run: Option<String>,
    /// The panel's Suggested section shows every suggestion.
    suggestion_open: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    orb: None,
    chat: None,
    new_chat: false,
    in_chats: false,
    panel: false,
    routine_custom: false,
    routine_schedule: None,
    runs: BTreeMap::new(),
    draft: String::new(),
    unsent: BTreeMap::new(),
    notice: None,
    panel_notice: None,
    renaming: None,
    renaming_orb: None,
    naming: false,
    sidebar_notice: None,
    choices: BTreeMap::new(),
    run: None,
    suggestion_open: false,
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|error| error.into_inner())
}

struct Ai;

impl Plugin for Ai {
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
            ObjectType {
                name: ORB.into(),
                schema: ORB_SCHEMA.into(),
            },
            ObjectType {
                name: ORB_RUN.into(),
                schema: ORB_RUN_SCHEMA.into(),
            },
        ]
    }

    fn pages() -> Vec<Page> {
        vec![Page {
            id: PAGE.into(),
            title: "Orbs".into(),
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
        vec![
            Command {
                id: "new-orb".into(),
                title: "New orb".into(),
                palette: true,
                plugins: false,
            },
            Command {
                id: "new-chat".into(),
                title: "New chat".into(),
                palette: true,
                plugins: false,
            },
        ]
    }

    fn run_command(id: String, _input: String) -> Result<String, String> {
        match id.as_str() {
            "new-orb" => {
                {
                    let mut state = state();
                    state.run = None;
                    state.naming = true;
                    state.renaming_orb = None;
                    state.sidebar_notice = None;
                }
                navigation::open_page(PAGE).map_err(|error| reason(&error))?;
                Ok(String::new())
            }
            "new-chat" => {
                {
                    let mut state = state();
                    state.orb = None;
                    state.chat = None;
                    state.new_chat = true;
                    state.in_chats = true;
                    state.panel = false;
                    state.routine_custom = false;
                    state.routine_schedule = None;
                    state.notice = None;
                    state.renaming = None;
                    state.renaming_orb = None;
                    state.run = None;
                }
                navigation::open_page(PAGE).map_err(|error| reason(&error))?;
                Ok(String::new())
            }
            _ => Err(format!("AI has no command {id}.")),
        }
    }

    fn render_panel(object: String) -> Vec<Node> {
        let mut view = View::panel("chat-panel", Some("Chat"));
        match chat_of(&object) {
            Some(_) => {
                view.button(View::ROOT, "open-chat", "Open chat");
            }
            None => {
                view.text(View::ROOT, "where", "Chat not found");
            }
        }
        view.into_nodes()
    }

    /// Noura opened the page on a run, as from Reply in Waiting for you or
    /// a notification: show its chat.
    fn handle_kernel_event(event: KernelEvent) {
        if let KernelEvent::RunOpened(opening) = event {
            let mut state = state();
            page::open_chat(&mut state, &opening.chat);
            if opening.orb != look::DEFAULT_ORB {
                state.orb = Some(opening.orb);
                state.in_chats = false;
            }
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

/// The chat an object of the plugin's types belongs to: a chat itself, or
/// a message's chat.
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
    match error {
        Error::CapabilityNotDeclared(capability) => {
            format!("The AI plugin isn't allowed the {capability} capability.")
        }
        Error::NotFound(_) => "Noura can't find it.".to_owned(),
        Error::RevisionConflict(_) => {
            "The chat changed elsewhere. Showing the latest version.".to_owned()
        }
        Error::AlreadyExists(_) => "An Orb already has that name.".to_owned(),
        Error::InvalidProperty(problem) => match problem.property.as_str() {
            "triggers" => "Noura can't read that trigger.".to_owned(),
            "model" => "Noura can't use that model name.".to_owned(),
            _ => format!("The Orb's {} isn't valid.", problem.property),
        },
        Error::IdentityConflict(_) => "This chat is in more than one file, as after a copy in \
            another app, so it takes no messages until you remove the copy."
            .to_owned(),
        Error::Failed(message) => message.clone(),
        _ => "Noura couldn't do that.".to_owned(),
    }
}

plugin_sdk::export!(Ai);

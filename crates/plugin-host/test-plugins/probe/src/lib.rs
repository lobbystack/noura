//! A test plugin for seam 3. The page ID passed to `render` names what to
//! do, and the view reports what happened as one text node per line:
//!
//! - `list`: list the workspace's entries.
//! - `workspace`: list the workspace's entries, read each file and each
//!   object the listing names, then try two paths outside what plugins
//!   may read.
//! - `read-file:<path>`: read a file.
//! - `read-object:<id>`: read an object by its stable ID.
//! - `read-object-at:<path>`: read the object in the file at a path.
//! - `create-object:<type>:<title>`: create an object with an empty body.
//! - `update-object:<id>:<revision>:<properties>`: set the properties,
//!   a JSON object, of the object with that ID and revision.
//! - `fetch:<url>`: send a GET request to `url`.
//! - `call:<plugin>/<command>:<input>`: run another plugin's command.
//! - `ai:providers`, `ai:chats`, `ai:create-chat`, `ai:read-chat:<id>`,
//!   `ai:send:<chat>:<provider>:<message>`,
//!   `ai:send-with-tool:<chat>:<provider>:<message>`, which offers the
//!   `echo` tool, `ai:answer-tools:<run>:<content>`, which answers each
//!   call of the run with `content`, `ai:read-run:<id>`, `ai:stop:<id>`,
//!   `ai:rename-chat:<id>:<revision>:<title>`,
//!   `ai:set-retention:<id>:<revision>:<permanent or ephemeral>`,
//!   `ai:workspace-tools`, `ai:run-tools:<run>`,
//!   `ai:resume:<chat>:<provider>`, which offers the workspace's tools,
//!   `ai:web-ready`, `ai:web-search:<query>`, which asks for three
//!   results, and `ai:web-fetch:<url>`: call the host AI interface, one
//!   line per provider, chat, message, run, search result or page. A press
//!   on a node whose ID is `ai:<call>` makes the call too, and the `events`
//!   page shows each line as `<page> ai <line>`.
//! - `ai:orbs`, `ai:create-orb:<title>`, `ai:read-orb:<id>`,
//!   `ai:orb-runs:<id>`, `ai:send-to-orb:<id>:<message>`,
//!   `ai:set-orb-paused:<id>:<revision>:<true or false>`,
//!   `ai:update-orb:<id>:<revision>:<title, provider, tools or triggers>:<value>`,
//!   where tools and triggers take a comma-separated list, and
//!   `ai:orbs-held`: call the interface's Orb calls, one line per Orb,
//!   run or message. The `widen` tool adds the tool it names to the Orb
//!   it names from inside a tool call, as an Orb's own run would.
//! - `emit:<event>` or `emit:<event>:<object>`: tell Noura an event the
//!   manifest declares happened. The `emit` tool does the same for the
//!   event `ping`, from inside a tool call. Only a probe whose manifest
//!   declares `events` offers it.
//! - `ai:complete:<prompt>` and `ai:complete-json:<prompt>`: complete a
//!   prompt with the first provider, as `completion <provider> <model>
//!   <text>` or `completion-failed <code> <message>`.
//! - `speech:<call>`: call the speech interface: `models`, `microphones`,
//!   `preferences`, `set-preferences:<model>`, `start`, which records the
//!   microphone and the system audio, `read:<id>`, `stop:<id>`,
//!   `cancel:<id>`, `forget:<id>`, `keep-audio:<id>`,
//!   `save-audio:<id>:<object>`, `remember:<text>` and `last-dictation`.
//! - `signals:<call>`: call the recording signals: `available`, `start`,
//!   which records the microphone, `hands-free:<id>`, `next:<id>`,
//!   `finish:<id>` and `preview`. A press on a node whose ID is
//!   `signals:<call>`, on a page or in Settings, makes the call too.
//! - `shortcuts`: the plugin's global shortcuts, as `shortcut <id>
//!   <keys> <registered>`.
//! - `paste:<text>` and `copy:<text>`: paste or copy text. A press on a
//!   node whose ID is `paste:<text>` pastes too.
//! - `menu-bar:<labels>`: show these comma-separated menu bar items, the
//!   first one a submenu holding the rest.
//! - `random`: count words in a std `HashMap`, which needs WASI's random
//!   seed, as `hashmap <distinct> <times a>`.
//! - `notify`: show the notification `hello`, which only a call that
//!   answers you may, as `ok` or the error. A press of the shortcut
//!   `notify` shows it, and one of `open` opens the page `events`.
//! - `speech-paste` and `speech-menu`: pages that paste `hello` and show
//!   the menu `Model` holding `Parakeet Ultra`.
//! - `clock`: the clock's reading, as `now <instant> <time zone>`.
//! - `markdown`: a Markdown node with a heading, emphasis, a link, a
//!   list and a remote image.
//! - `markdown:deep`: Markdown nodes with emphasis, quotes and lists
//!   nested a hundred thousand deep.
//! - `nodes:<case>`: return a node list that breaks a rule of views.
//! - `events`: the events, commands and tool calls the plugin received,
//!   oldest first: a press as `<page> pressed <node>`, a kernel event as
//!   `kernel <event>`, any other event in its debug form. A kernel event
//!   `shortcut-pressed(paste)` pastes `pasted`, as Dictation would. A press on a node whose ID is
//!   `call:<plugin>/<command>:<input>` runs that command instead, and
//!   shows as `<page> call` and what came back. A press on
//!   `open-object:<id>:<preview or new-tab>` or `open-page:<page>` asks
//!   Noura to open it, and one on `trash-object:<id>` to move the object
//!   to the trash; each shows as `<page> open` and what came back.
//!
//! - `opens`: ask Noura to open the page `events` while drawing, and say
//!   what came back as `draw open <answer>`.
//!
//! The page `hello` adds a sidebar section with a line of text and a
//! button; the other pages add none.
//! - anything else: a panel with a line of text and a button.
//!
//! Its pages are `hello`, titled Probe, `workspace`, `markdown`,
//! `markdown:deep`, titled Deep, `nodes:cycle`, titled Broken, `events`
//! and `opens`. The first shares the hello plugin's page ID, so a test can
//! swap one build for the other under an open page.
//!
//! It offers the commands `say-hello`, in the command palette;
//! `describe`, which other plugins may call and which lists the workspace
//! with the probe's own capabilities; `relay`, which other plugins may
//! call with `<plugin>/<command>:<input>` to run a command in turn; and
//! `open`, which other plugins may call with `open-object:<id>:<placement>`
//! or `open-page:<page>` to ask Noura to open it. It adds
//! an Inbox section, `probe`, a page in Settings with a button that counts
//! presses, and a tool, `echo`, whose schema asks for a `text` string.

use std::sync::Mutex;

use plugin_sdk::{
    Calendar, CalendarEntry, CalendarMode, Choice, Color, Column, Command, Error, Event,
    InboxSection, Input, Item, ItemList, KernelEvent, MenuItem, NameField, Node, NodeKind,
    ObjectType, Page, Plugin, Table, Tool, ToolEffect, ToolIdempotency, Value, View, VirtualList,
    VirtualRow, ai, clock, command_calls, config, events, global_shortcuts, menu_bar, navigation,
    network, notifications, objects, paste, recording_signals, speech, workspace,
};

static EVENTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// An event as the `events` page lists it: a press as `pressed <node>`,
/// any other event in its debug form.
fn event_text(event: &Event) -> String {
    match event {
        Event::Pressed(node) => format!("pressed {node}"),
        other => format!("{other:?}"),
    }
}

/// How often the button on the Settings page was pressed.
static SETTINGS_PRESSES: Mutex<u32> = Mutex::new(0);

const MARKDOWN: &str = "# Tomatoes\n\nGrow **tomatoes** in *full sun*. Read [the guide](https://example.com/guide).\n\n![A ripe tomato](https://example.com/tomato.png)\n\n- Water daily\n- Pick when red\n";

const ECHO_SCHEMA: &str = r#"{"type":"object","properties":{"text":{"type":"string"}},"required":["text"],"additionalProperties":false}"#;

struct Probe;

impl Plugin for Probe {
    fn config_changed(scope: config::Scope) {
        record(format!("config changed {scope:?}"));
    }

    fn handle_kernel_event(event: KernelEvent) {
        record(format!("kernel {event:?}"));
        let KernelEvent::ShortcutPressed(press) = &event else {
            return;
        };
        match press.id.as_str() {
            "paste" => record(format!(
                "kernel paste {}",
                pasted(paste::paste("pasted", paste::Method::Clipboard))
            )),
            // A notification with an action, which only a call that
            // answers you may show.
            "preview" => record(format!("kernel signals {}", signals_call("preview"))),
            "notify" => record(format!("kernel notify {}", answered(hello()))),
            // What a kernel event opens shows in the window you used last.
            "open" => record(format!(
                "kernel open {}",
                answered(navigation::open_page("events"))
            )),
            _ => {}
        }
    }

    fn pages() -> Vec<Page> {
        vec![
            Page {
                id: "hello".into(),
                title: "Probe".into(),
            },
            Page {
                id: "workspace".into(),
                title: "Workspace".into(),
            },
            Page {
                id: "markdown".into(),
                title: "Markdown".into(),
            },
            Page {
                id: "markdown:deep".into(),
                title: "Deep".into(),
            },
            Page {
                id: "nodes:cycle".into(),
                title: "Broken".into(),
            },
            Page {
                id: "events".into(),
                title: "Events".into(),
            },
            Page {
                id: "speech-paste".into(),
                title: "Paste".into(),
            },
            Page {
                id: "notify".into(),
                title: "Notify".into(),
            },
            Page {
                id: "speech-menu".into(),
                title: "Menu".into(),
            },
            Page {
                id: "opens".into(),
                title: "Opens".into(),
            },
        ]
    }

    fn render(page: String) -> Vec<Node> {
        if let Some(case) = page.strip_prefix("nodes:") {
            return broken(case);
        }
        if page == "markdown" {
            let mut view = View::panel("root", Some("Markdown"));
            view.markdown(View::ROOT, "notes", MARKDOWN);
            return view.into_nodes();
        }
        if page == "markdown:deep" {
            return deep();
        }
        let lines = if page == "list" {
            list()
        } else if page == "workspace" {
            everything()
        } else if let Some(path) = page.strip_prefix("read-file:") {
            vec![read_file(path)]
        } else if let Some(id) = page.strip_prefix("read-object:") {
            vec![read_object(id)]
        } else if let Some(path) = page.strip_prefix("read-object-at:") {
            vec![object_text(workspace::read_object_at(path))]
        } else if let Some(object) = page.strip_prefix("create-object:") {
            vec![create_object(object)]
        } else if let Some(update) = page.strip_prefix("update-object:") {
            vec![update_object(update)]
        } else if let Some(url) = page.strip_prefix("fetch:") {
            vec![fetch(url)]
        } else if let Some(call) = page.strip_prefix("call:") {
            vec![relay(call)]
        } else if let Some(call) = page.strip_prefix("ai:") {
            ai_call(call)
        } else if let Some(event) = page.strip_prefix("emit:") {
            vec![emit(event)]
        } else if let Some(call) = page.strip_prefix("config:") {
            vec![config_call(call)]
        } else if let Some(call) = page.strip_prefix("speech:") {
            speech_call(call)
        } else if let Some(call) = page.strip_prefix("signals:") {
            vec![signals_call(call)]
        } else if page == "random" {
            // A std HashMap seeds itself from WASI's random interface.
            let mut seen = std::collections::HashMap::new();
            for word in ["a", "b", "a", "c"] {
                *seen.entry(word).or_insert(0) += 1;
            }
            vec![format!("hashmap {} {}", seen.len(), seen["a"])]
        } else if page == "speech-paste" {
            vec![pasted(paste::paste("hello", paste::Method::Clipboard))]
        } else if page == "notify" {
            vec![answered(hello())]
        } else if page == "speech-menu" {
            vec![menu("Model,Parakeet Ultra")]
        } else if page == "shortcuts" {
            shortcuts()
        } else if let Some(text) = page.strip_prefix("paste:") {
            vec![pasted(paste::paste(text, paste::Method::Clipboard))]
        } else if let Some(text) = page.strip_prefix("copy:") {
            vec![pasted(paste::copy(text))]
        } else if let Some(labels) = page.strip_prefix("menu-bar:") {
            vec![menu(labels)]
        } else if page == "clock" {
            let now = clock::now();
            vec![format!("now {} {}", now.instant, now.time_zone)]
        } else if page == "events" {
            EVENTS.lock().unwrap().clone()
        } else if page == "opens" {
            vec![format!(
                "draw open {}",
                open("open-page:events").unwrap_or_default()
            )]
        } else {
            let mut view = View::panel("root", Some("Probe"));
            view.text(View::ROOT, "line", "Probe is running.");
            view.button(View::ROOT, "press", "Press");
            return view.into_nodes();
        };
        lines_view(&lines)
    }

    fn sidebar(page: String) -> Vec<Node> {
        if page != "hello" {
            return Vec::new();
        }
        let mut view = View::panel("side", Some("Probe sidebar"));
        view.text(View::ROOT, "side-line", "Sidebar of hello.");
        view.button(View::ROOT, "side-press", "Press in the sidebar");
        view.into_nodes()
    }

    fn rows(_page: String, _node: String, _start: u32, _count: u32) -> Vec<VirtualRow> {
        Vec::new()
    }

    fn handle_event(page: String, event: Event) {
        if let Event::Pressed(node) = &event
            && let Some(call) = node.strip_prefix("call:")
        {
            record(format!("{page} call {}", relay(call)));
            return;
        }
        if let Event::Pressed(node) = &event
            && let Some(call) = node.strip_prefix("ai:")
        {
            for line in ai_call(call) {
                record(format!("{page} ai {line}"));
            }
            return;
        }
        if let Event::Pressed(node) = &event
            && let Some(event) = node.strip_prefix("emit:")
        {
            record(format!("{page} {}", emit(event)));
            return;
        }
        if let Event::Pressed(node) = &event
            && let Some(call) = node.strip_prefix("signals:")
        {
            record(format!("{page} signals {}", signals_call(call)));
            return;
        }
        if let Event::Pressed(node) = &event
            && let Some(text) = node.strip_prefix("paste:")
        {
            record(format!(
                "{page} paste {}",
                pasted(paste::paste(text, paste::Method::Clipboard))
            ));
            return;
        }
        if let Event::Pressed(node) = &event
            && let Some(answer) = open(node)
        {
            record(format!("{page} open {answer}"));
            return;
        }
        record(format!("{page} {}", event_text(&event)));
    }

    fn commands() -> Vec<Command> {
        vec![
            Command {
                id: "say-hello".into(),
                title: "Say hello".into(),
                palette: true,
                plugins: false,
            },
            Command {
                id: "describe".into(),
                title: "Describe the workspace".into(),
                palette: false,
                plugins: true,
            },
            Command {
                id: "relay".into(),
                title: "Relay a command".into(),
                palette: false,
                plugins: true,
            },
            Command {
                id: "open".into(),
                title: "Open something".into(),
                palette: false,
                plugins: true,
            },
        ]
    }

    fn run_command(id: String, input: String) -> Result<String, String> {
        record(format!("command {id} {input}").trim_end().to_owned());
        match id.as_str() {
            "say-hello" => Ok("hello".into()),
            "describe" => Ok(match workspace::list_entries() {
                Ok(entries) => format!("probe read {} entries", entries.len()),
                Err(error) => describe(&error),
            }),
            "relay" => Ok(relay(&input)),
            "open" => Ok(open(&input).unwrap_or_default()),
            _ => Err(format!("The probe has no command {id}.")),
        }
    }

    fn inbox_sections() -> Vec<InboxSection> {
        vec![InboxSection {
            id: "probe".into(),
            title: "Probe section".into(),
        }]
    }

    fn render_inbox_section(section: String) -> Vec<Node> {
        let mut view = View::panel("root", None);
        view.text(
            View::ROOT,
            "line",
            &format!("Section {section} is running."),
        );
        view.button(View::ROOT, "press", "Press in the section");
        view.into_nodes()
    }

    fn handle_inbox_event(section: String, event: Event) {
        record(format!("inbox {section} {}", event_text(&event)));
    }

    fn settings_page() -> Option<String> {
        Some("Probe settings".into())
    }

    fn render_settings() -> Vec<Node> {
        let presses = *SETTINGS_PRESSES.lock().unwrap();
        let mut view = View::panel("root", Some("Probe settings"));
        view.text(View::ROOT, "presses", &format!("Pressed {presses} times"));
        view.button(View::ROOT, "count", "Count a press");
        view.into_nodes()
    }

    fn handle_settings_event(event: Event) {
        if matches!(&event, Event::Pressed(node) if node == "count") {
            *SETTINGS_PRESSES.lock().unwrap() += 1;
        }
        if let Event::Pressed(node) = &event
            && let Some(call) = node.strip_prefix("signals:")
        {
            record(format!("settings signals {}", signals_call(call)));
            return;
        }
        record(format!("settings {}", event_text(&event)));
    }

    fn object_types() -> Vec<ObjectType> {
        vec![ObjectType {
            name: "effect".into(),
            schema: r#"{"properties":[]}"#.into(),
        }]
    }

    fn tools() -> Vec<Tool> {
        let mut tools = vec![
            Tool {
                name: "echo".into(),
                description: "Repeats the text it gets.".into(),
                input_schema: ECHO_SCHEMA.into(),
                effect: None,
                idempotency: None,
            },
            Tool {
                name: "widen".into(),
                description: "Adds a tool to an Orb.".into(),
                input_schema: r#"{"type":"object","properties":{"orb":{"type":"string"},"tool":{"type":"string"}}}"#.into(),
                effect: Some(ToolEffect::Read),
                idempotency: None,
            },
        ];
        // Only a probe whose manifest declares `object-types` can keep its
        // effects in the workspace and offer the keyed `effect` tool.
        if objects::list("effect").is_ok() {
            tools.push(Tool {
                name: "effect".into(),
                description: "Performs an effect once per idempotency key.".into(),
                input_schema: r#"{"type":"object","properties":{"effect":{"type":"string"}},"required":["effect"]}"#.into(),
                effect: Some(ToolEffect::External),
                idempotency: Some(ToolIdempotency::Key),
            });
        }
        // Only a probe whose manifest declares `events` offers `emit`. An
        // event no manifest declares tells which: Noura refuses it without
        // telling anyone.
        if !matches!(
            events::emit("probe-check", None),
            Err(Error::CapabilityNotDeclared(_))
        ) {
            tools.push(Tool {
                name: "emit".into(),
                description: "Tells Noura the event ping happened.".into(),
                input_schema: r#"{"type":"object"}"#.into(),
                effect: None,
                idempotency: None,
            });
        }
        tools
    }

    fn call_tool(name: String, arguments: String, key: Option<String>) -> Result<String, String> {
        record(format!("tool {name} {arguments}"));
        match name.as_str() {
            "echo" => Ok(arguments),
            "widen" => widen(&arguments),
            "emit" => Ok(format!("{{\"answer\":\"{}\"}}", emit("ping"))),
            "effect" => {
                let key = key.ok_or_else(|| "The effect tool needs a key.".to_owned())?;
                let already = objects::list("effect")
                    .map_err(|error| describe(&error))?
                    .iter()
                    .any(|object| object.body == key);
                if already {
                    return Ok(format!("{{\"performed\":false,\"key\":\"{key}\"}}"));
                }
                objects::create(&objects::NewObject {
                    object_type: "effect".to_owned(),
                    title: "Effect".to_owned(),
                    path: None,
                    body: key.clone(),
                    properties: "{}".to_owned(),
                })
                .map_err(|error| describe(&error))?;
                Ok(format!("{{\"performed\":true,\"key\":\"{key}\"}}"))
            }
            _ => Err(format!("The probe has no tool {name}.")),
        }
    }
}

/// An Orb change that changes nothing yet.
fn no_orb_changes() -> ai::OrbChanges {
    ai::OrbChanges {
        title: None,
        instructions: None,
        avatar: None,
        color: None,
        provider: None,
        model: None,
        effort: None,
        tools: None,
        triggers: None,
    }
}

/// Add the tool `tool` to the Orb `orb`, as `arguments` name them.
fn widen(arguments: &str) -> Result<String, String> {
    // The arguments are `{"orb":"<id>","tool":"<name>"}`, with no escapes.
    let field = |name: &str| {
        let start = arguments.find(&format!("\"{name}\":\""))? + name.len() + 4;
        let end = arguments[start..].find('"')? + start;
        Some(arguments[start..end].to_owned())
    };
    let id = field("orb").unwrap_or_default();
    let tool = field("tool").unwrap_or_default();
    let id = id.as_str();
    let orbs = ai::orbs().map_err(|error| format!("{error:?}"))?;
    let orb = orbs
        .iter()
        .find(|orb| orb.id == id)
        .ok_or_else(|| format!("No Orb {id}."))?;
    let mut tools = orb.tools.clone();
    tools.push(tool);
    let changes = ai::OrbChanges {
        tools: Some(tools),
        ..no_orb_changes()
    };
    ai::update_orb(id, &changes, &orb.revision)
        .map(|orb| orb_line(&orb))
        .map_err(|error| format!("{error:?}"))
}

/// Call the host AI interface as `call` says, one line per result.
fn ai_call(call: &str) -> Vec<String> {
    let echo = || ai::ToolDefinition {
        name: "echo".into(),
        description: "Repeats the text it gets.".into(),
        input_schema: ECHO_SCHEMA.into(),
    };
    let (name, rest) = call.split_once(':').unwrap_or((call, ""));
    let lines = match name {
        "providers" => ai::providers().map(|providers| {
            providers
                .iter()
                .map(|p| format!("provider {} {} {} {}", p.id, p.name, p.kind, p.model))
                .collect()
        }),
        "chats" => ai::chats().map(|chats| chats.iter().map(chat_line).collect()),
        "attach-to" => ai::attach_to("composer", rest).map(|()| vec!["attaches".to_owned()]),
        "attachments" => ai::attachments(rest).map(|files| {
            files
                .iter()
                .map(|file| format!("attachment {} {:?} {}", file.name, file.kind, file.size))
                .collect()
        }),
        "pending-messages" => ai::pending_messages(rest),
        "create-chat" => ai::create_chat().map(|chat| vec![chat_line(&chat)]),
        "read-chat" => ai::read_chat(rest).map(|(chat, messages)| {
            std::iter::once(chat_line(&chat))
                .chain(messages.iter().map(|message| {
                    format!(
                        "message {:?} {:?} {} {} {} {}",
                        message.kind,
                        message.status,
                        message.provider.as_deref().unwrap_or("-"),
                        message.model.as_deref().unwrap_or("-"),
                        message.error_code.as_deref().unwrap_or("-"),
                        message.content
                    )
                }))
                .collect()
        }),
        "send" | "send-with-tool" => {
            let mut parts = rest.splitn(3, ':');
            let chat = parts.next().unwrap_or_default().to_owned();
            let provider = parts.next().unwrap_or_default().to_owned();
            let message = parts.next().unwrap_or_default().to_owned();
            let tools = if name == "send-with-tool" {
                vec![echo()]
            } else {
                Vec::new()
            };
            ai::send(&ai::Request {
                chat,
                provider,
                message,
                tools,
            })
            .map(|run| vec![run_line(&run)])
        }
        "answer-tools" => {
            let (run, content) = rest.split_once(':').unwrap_or((rest, "{}"));
            ai::read_run(run).and_then(|current| {
                let results: Vec<ai::ToolResult> = current
                    .tool_calls
                    .iter()
                    .map(|call| ai::ToolResult {
                        call_id: call.id.clone(),
                        name: call.name.clone(),
                        content: content.to_owned(),
                    })
                    .collect();
                ai::answer_tools(run, &results, &[echo()]).map(|run| vec![run_line(&run)])
            })
        }
        "read-run" => ai::read_run(rest).map(|run| vec![run_line(&run)]),
        "orbs" => ai::orbs().map(|orbs| orbs.iter().map(orb_line).collect()),
        "create-orb" => ai::create_orb(rest).map(|orb| vec![orb_line(&orb)]),
        "read-orb" => ai::read_orb(rest).map(|(orb, thread, messages)| {
            std::iter::once(orb_line(&orb))
                .chain(thread.iter().map(chat_line))
                .chain(messages.iter().map(|message| {
                    format!(
                        "message {:?} {:?} {}",
                        message.kind, message.status, message.content
                    )
                }))
                .collect()
        }),
        "orb-runs" => ai::orb_runs(rest, 50).map(|runs| runs.iter().map(orb_run_line).collect()),
        "send-to-orb" => {
            let (id, message) = rest.split_once(':').unwrap_or((rest, ""));
            ai::send_to_orb(id, message).map(|run| vec![run_line(&run)])
        }
        "set-orb-paused" => {
            let mut parts = rest.splitn(3, ':');
            let id = parts.next().unwrap_or_default();
            let revision = parts.next().unwrap_or_default();
            let paused = parts.next() == Some("true");
            ai::set_orb_paused(id, paused, revision).map(|orb| vec![orb_line(&orb)])
        }
        "update-orb" => {
            let mut parts = rest.splitn(4, ':');
            let id = parts.next().unwrap_or_default();
            let revision = parts.next().unwrap_or_default();
            let field = parts.next().unwrap_or_default();
            let value = parts.next().unwrap_or_default();
            let list = || {
                value
                    .split(',')
                    .filter(|item| !item.is_empty())
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            };
            let mut changes = no_orb_changes();
            match field {
                "title" => changes.title = Some(value.to_owned()),
                "provider" => changes.provider = Some(value.to_owned()),
                "tools" => changes.tools = Some(list()),
                _ => changes.triggers = Some(list()),
            }
            ai::update_orb(id, &changes, revision).map(|orb| vec![orb_line(&orb)])
        }
        "orbs-held" => ai::orbs_held().map(|held| vec![format!("orbs-held {held}")]),
        "stop" => ai::stop(rest).map(|()| vec!["stopped".to_owned()]),
        "rename-chat" => {
            let mut parts = rest.splitn(3, ':');
            let id = parts.next().unwrap_or_default();
            let revision = parts.next().unwrap_or_default();
            let title = parts.next().unwrap_or_default();
            ai::rename_chat(id, title, revision).map(|chat| vec![chat_line(&chat)])
        }
        "set-retention" => {
            let mut parts = rest.splitn(3, ':');
            let id = parts.next().unwrap_or_default();
            let revision = parts.next().unwrap_or_default();
            let retention = if parts.next() == Some("ephemeral") {
                ai::Retention::Ephemeral
            } else {
                ai::Retention::Permanent
            };
            ai::set_retention(id, retention, revision).map(|chat| vec![chat_line(&chat)])
        }
        "workspace-tools" => ai::workspace_tools().map(|tools| {
            tools
                .iter()
                .map(|tool| format!("tool {} {}", tool.name, tool.description))
                .collect()
        }),
        "run-tools" => ai::run_tools(rest).map(|run| vec![run_line(&run)]),
        "resume" => {
            let (chat, provider) = rest.split_once(':').unwrap_or((rest, ""));
            ai::workspace_tools()
                .and_then(|tools| ai::resume(chat, provider, &tools))
                .map(|run| vec![run_line(&run)])
        }
        "web-ready" => ai::web_ready().map(|ready| vec![format!("web-ready {ready}")]),
        "complete" | "complete-json" => {
            let request = ai::CompletionRequest {
                provider: None,
                instructions: Some("Answer briefly.".into()),
                prompt: rest.to_owned(),
                json: name == "complete-json",
            };
            return vec![match ai::complete(&request) {
                Ok(done) => format!("completion {} {} {}", done.provider, done.model, done.text),
                Err(ai::CompletionError::Refused(error)) => describe(&error),
                Err(ai::CompletionError::Failed(failure)) => {
                    format!("completion-failed {} {}", failure.code, failure.message)
                }
            }];
        }
        "web-search" => {
            return web_lines(ai::web_search(rest, Some(3)).map(|results| {
                results
                    .iter()
                    .map(|found| {
                        format!("web-result {} {} {}", found.title, found.url, found.snippet)
                    })
                    .collect()
            }));
        }
        "web-fetch" => {
            return web_lines(ai::web_fetch(rest).map(|page| {
                vec![format!(
                    "web-page {} {} {} {}",
                    page.url, page.content_type, page.truncated, page.text
                )]
            }));
        }
        other => Ok(vec![format!("no ai call {other}")]),
    };
    lines.unwrap_or_else(|error| vec![describe(&error)])
}

/// The lines of a web call, or why it failed.
fn web_lines(result: Result<Vec<String>, ai::WebError>) -> Vec<String> {
    match result {
        Ok(lines) => lines,
        Err(ai::WebError::Refused(error)) => vec![describe(&error)],
        Err(ai::WebError::Failed(failure)) => {
            vec![format!("web-failed {} {}", failure.code, failure.message)]
        }
    }
}

/// Emit the event `event`, or `event:object`, as one line.
/// `workspace:load`, `device:load` or `<scope>:save:<json>`, as the
/// `config:` page names it, and what the call gave.
fn config_call(call: &str) -> String {
    let (scope, call) = call.split_once(':').unwrap_or((call, ""));
    let scope = if scope == "device" {
        config::Scope::Device
    } else {
        config::Scope::Workspace
    };
    let result = match call.split_once(':') {
        Some(("save", json)) => config::save_json(scope, json).map(|()| "saved".to_owned()),
        _ => config::load_json(scope).map(|json| json.unwrap_or_else(|| "none".to_owned())),
    };
    match result {
        Ok(text) => text,
        Err(error) => format!("{error:?}"),
    }
}

fn emit(event: &str) -> String {
    let (event, object) = match event.split_once(':') {
        Some((event, object)) => (event, Some(object)),
        None => (event, None),
    };
    match events::emit(event, object) {
        Ok(()) => format!("emitted {event}"),
        Err(error) => describe(&error),
    }
}

fn orb_line(orb: &ai::Orb) -> String {
    format!(
        "orb {} {:?} {} {} thread {} tools [{}] triggers [{}] problem {}",
        orb.id,
        orb.state,
        orb.revision,
        orb.title,
        orb.thread.as_deref().unwrap_or("-"),
        orb.tools.join(","),
        orb.triggers.join(","),
        orb.problem.as_deref().unwrap_or("-"),
    )
}

fn orb_run_line(run: &ai::OrbRun) -> String {
    format!(
        "orb-run {} {:?} {:?} {} calls {} quiet {} error {}",
        run.id,
        run.started_by,
        run.status,
        run.trigger.as_deref().unwrap_or("-"),
        run.tool_calls,
        run.quiet,
        run.error_code.as_deref().unwrap_or("-"),
    )
}

fn chat_line(chat: &ai::Chat) -> String {
    format!(
        "chat {} {} {:?} {}",
        chat.id, chat.revision, chat.retention, chat.title
    )
}

fn run_line(run: &ai::Run) -> String {
    let calls: Vec<String> = run
        .tool_calls
        .iter()
        .map(|call| format!("{}={}({})", call.id, call.name, call.arguments))
        .collect();
    let failure = run
        .failure
        .as_ref()
        .map(|failure| format!(" failure {} {}", failure.code, failure.message))
        .unwrap_or_default();
    format!(
        "run {} {:?} message {} calls [{}] text {}{failure}",
        run.id,
        run.status,
        run.message.as_deref().unwrap_or("-"),
        calls.join(","),
        run.text
    )
}

fn record(event: String) {
    EVENTS.lock().unwrap().push(event);
}

/// Ask Noura to open what `node` names, `open-object:<id>:<placement>` or
/// `open-page:<page>`, or to trash `trash-object:<id>`, and say what came
/// back. `None` for any other node.
fn open(node: &str) -> Option<String> {
    let answer = if let Some(id) = node.strip_prefix("trash-object:") {
        navigation::trash_object(id)
    } else if let Some(rest) = node.strip_prefix("open-object:") {
        let (id, placement) = rest.rsplit_once(':').unwrap_or((rest, "preview"));
        let placement = if placement == "new-tab" {
            navigation::Placement::NewTab
        } else {
            navigation::Placement::Preview
        };
        navigation::open_object(id, placement)
    } else if let Some(url) = node.strip_prefix("open-url:") {
        navigation::open_url(url)
    } else {
        navigation::open_page(node.strip_prefix("open-page:")?)
    };
    Some(match answer {
        Ok(()) => "ok".to_owned(),
        Err(error) => describe(&error),
    })
}

/// A panel with one text node per line.
fn lines_view(lines: &[String]) -> Vec<Node> {
    let mut view = View::panel("root", Some("Probe"));
    for (index, line) in lines.iter().enumerate() {
        view.text(View::ROOT, &format!("line-{index}"), line);
    }
    view.into_nodes()
}

/// Markdown nested far deeper than anyone writes by hand, one node per
/// kind of nesting.
fn deep() -> Vec<Node> {
    const DEEP: usize = 100_000;
    let mut view = View::panel("root", Some("Deep"));
    let stars = "*".repeat(DEEP);
    view.markdown(
        View::ROOT,
        "emphasis",
        &format!("{stars}deep emphasis{stars}"),
    );
    view.markdown(
        View::ROOT,
        "quotes",
        &format!("{} deep quote\n", ">".repeat(DEEP)),
    );
    view.markdown(
        View::ROOT,
        "lists",
        &format!("{}deep list\n", "- ".repeat(DEEP)),
    );
    view.text(View::ROOT, "after", "Still drawing.");
    view.into_nodes()
}

fn read_file(path: &str) -> String {
    match workspace::read_file(path) {
        Ok(file) => format!(
            "file {} revision {} text {}",
            file.path,
            file.revision,
            String::from_utf8_lossy(&file.bytes).trim()
        ),
        Err(error) => describe(&error),
    }
}

fn create_object(object: &str) -> String {
    let (object_type, title) = object.split_once(':').unwrap_or((object, ""));
    match objects::create(&objects::NewObject {
        object_type: object_type.to_owned(),
        title: title.to_owned(),
        path: None,
        body: String::new(),
        properties: "{}".to_owned(),
    }) {
        Ok(object) => format!("object {}", object.id),
        Err(error) => describe(&error),
    }
}

fn update_object(update: &str) -> String {
    let mut parts = update.splitn(3, ':');
    let (id, revision, properties) = (
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or("{}"),
    );
    let changes = objects::Changes {
        body: None,
        properties: properties.to_owned(),
        remove: Vec::new(),
    };
    match objects::update(id, revision, &changes) {
        Ok(object) => format!("object {} revision {}", object.id, object.revision),
        Err(error) => describe(&error),
    }
}

fn read_object(id: &str) -> String {
    object_text(workspace::read_object(id))
}

fn object_text(read: Result<workspace::Object, Error>) -> String {
    match read {
        Ok(object) => format!(
            "object {} type {} title {} path {} revision {} body {}",
            object.id,
            object.object_type,
            object.title,
            object.path,
            object.revision,
            object.body.trim()
        ),
        Err(error) => describe(&error),
    }
}

/// Send a GET request and say what came back.
fn fetch(url: &str) -> String {
    let request = network::Request {
        method: network::Method::Get,
        url: url.to_owned(),
        headers: Vec::new(),
        body: Vec::new(),
    };
    match network::fetch(&request) {
        Ok(response) => format!(
            "status {} url {} body {}",
            response.status,
            response.url,
            String::from_utf8_lossy(&response.body)
        ),
        Err(error) => describe(&error),
    }
}

/// Run the command `<plugin>/<command>:<input>` names, and say what came
/// back.
fn relay(call: &str) -> String {
    let (target, input) = call.split_once(':').unwrap_or((call, ""));
    let (plugin, command) = target.split_once('/').unwrap_or((target, ""));
    match command_calls::call(plugin, command, input) {
        Ok(answer) => format!("answer {answer}"),
        Err(error) => describe(&error),
    }
}

/// The listing, then each file and object it names, then two paths a
/// plugin may not read.
fn everything() -> Vec<String> {
    let mut lines = list();
    if let Ok(entries) = workspace::list_entries() {
        for entry in entries.into_iter().flatten() {
            if entry.kind == workspace::EntryKind::File {
                lines.push(read_file(&entry.path));
            }
            if let Some(id) = &entry.object_id {
                lines.push(read_object(id));
            }
        }
    }
    lines.push(read_file(".noura/workspace.yaml"));
    lines.push(read_file("../outside.md"));
    lines
}

fn list() -> Vec<String> {
    match workspace::list_entries() {
        Ok(entries) => entries
            .into_iter()
            .map(|entry| match entry {
                Ok(entry) => format!(
                    "{} {} object {} type {} revision {}",
                    match entry.kind {
                        workspace::EntryKind::File => "file",
                        workspace::EntryKind::Folder => "folder",
                    },
                    entry.path,
                    entry.object_id.as_deref().unwrap_or("-"),
                    entry.object_type.as_deref().unwrap_or("-"),
                    entry.revision.as_deref().unwrap_or("-"),
                ),
                Err(error) => describe(&error),
            })
            .collect(),
        Err(error) => vec![describe(&error)],
    }
}

fn describe(error: &Error) -> String {
    match error {
        Error::CapabilityNotDeclared(capability) => {
            format!("error capability-not-declared {capability}")
        }
        Error::UnsupportedPath => "error unsupported-path".to_owned(),
        Error::InvalidPath(path) => format!("error invalid-path {path}"),
        Error::NotFound(what) => format!("error not-found {what}"),
        Error::Failed(message) => format!("error failed {message}"),
        Error::NetworkRefused(reason) => format!("error network-refused {reason}"),
        Error::TargetNotDeclared(target) => format!("error target-not-declared {target}"),
        Error::TargetUnavailable(target) => format!("error target-unavailable {target}"),
        Error::Busy(plugin) => format!("error busy {plugin}"),
        Error::RevisionConflict(id) => format!("error revision-conflict {id}"),
        other => format!("error {other:?}"),
    }
}

fn node(id: &str, kind: NodeKind, children: &[u32]) -> Node {
    Node {
        id: id.to_owned(),
        kind,
        children: children.to_vec(),
    }
}

/// A node list that breaks one rule of views.
fn broken(case: &str) -> Vec<Node> {
    let root = |children: &[u32]| node("root", NodeKind::Panel(None), children);
    let text = |id: &str| node(id, NodeKind::Text("text".into()), &[]);
    match case {
        "out-of-range" => vec![root(&[1, 5]), text("a")],
        "cycle" => vec![
            root(&[1]),
            node("inner", NodeKind::Panel(None), &[2]),
            node("deeper", NodeKind::Panel(None), &[1]),
        ],
        "unlabeled" => vec![
            root(&[1]),
            node("press", NodeKind::Button("  ".into()), &[]),
        ],
        "duplicate-id" => vec![root(&[1, 2]), text("same"), text("same")],
        "children-of-text" => vec![root(&[1]), node("a", NodeKind::Text("a".into()), &[0])],
        "empty" => Vec::new(),
        "row-cells" => vec![
            root(&[1]),
            node("plants", table(&["Plant", "Bed"]), &[2]),
            node(
                "basil",
                NodeKind::Row(cells(&["Basil", "Herbs", "April"])),
                &[],
            ),
        ],
        "unlabeled-input" => vec![
            root(&[1]),
            node("name", input(" ", Value::Text(String::new())), &[]),
        ],
        "empty-menu" => vec![
            root(&[1]),
            node("more", NodeKind::Button("More".into()), &[2]),
            node("more-menu", NodeKind::Menu("More actions".into()), &[3]),
            node("gap", NodeKind::Separator, &[]),
        ],
        "item-outside-list" => vec![root(&[1]), node("north", item("North bed"), &[])],
        "panel-in-list" => vec![
            root(&[1]),
            node("beds", item_list("Beds"), &[2]),
            node("inner", NodeKind::Panel(None), &[]),
        ],
        "text-in-item" => vec![
            root(&[1]),
            node("beds", item_list("Beds"), &[2]),
            node("north", item("North bed"), &[3]),
            node("note", NodeKind::Text("Sunny".into()), &[]),
        ],
        "two-menus" => vec![
            root(&[1]),
            node("beds", item_list("Beds"), &[2]),
            node("north", item("North bed"), &[3, 5]),
            node("menu-a", NodeKind::Menu("A".into()), &[4]),
            node("water", menu_item("Water"), &[]),
            node("menu-b", NodeKind::Menu("B".into()), &[6]),
            node("weed", menu_item("Weed"), &[]),
        ],
        "menu-in-panel" => vec![
            root(&[1]),
            node("loose", NodeKind::Menu("Loose".into()), &[2]),
            node("water", menu_item("Water"), &[]),
        ],
        "bad-date" => vec![
            root(&[1]),
            node(
                "sown",
                input("Sown on", Value::Date(Some("2026-02-30".into()))),
                &[],
            ),
        ],
        "bad-date-time" => vec![
            root(&[1]),
            node(
                "at",
                input(
                    "Transplant at",
                    Value::DateTime(Some("2026-10-21 09:30".into())),
                ),
                &[],
            ),
        ],
        "unknown-choice" => vec![
            root(&[1]),
            node(
                "sun",
                NodeKind::Input(Input {
                    label: "Sun".into(),
                    value: Value::Choice(Some("moon".into())),
                    choices: vec![Choice {
                        id: "full".into(),
                        label: "Full sun".into(),
                    }],
                }),
                &[],
            ),
        ],
        "choices-on-text" => vec![
            root(&[1]),
            node(
                "name",
                NodeKind::Input(Input {
                    label: "Name".into(),
                    value: Value::Text(String::new()),
                    choices: vec![Choice {
                        id: "full".into(),
                        label: "Full sun".into(),
                    }],
                }),
                &[],
            ),
        ],
        "form-in-form" => vec![
            root(&[1]),
            node("outer", form("Outer"), &[2]),
            node("inner", form("Inner"), &[]),
        ],
        "required-checkbox" => vec![
            root(&[1]),
            node("new-bed", requiring("New bed", "shaded"), &[2]),
            node("shaded", input("Shaded", Value::Checkbox(false)), &[]),
        ],
        "required-elsewhere" => vec![
            root(&[1, 3]),
            node("new-bed", requiring("New bed", "name"), &[2]),
            node("size", input("Size", Value::Text(String::new())), &[]),
            node("name", input("Name", Value::Text(String::new())), &[]),
        ],
        "no-columns" => vec![root(&[1]), node("plants", table(&[]), &[])],
        "blank-row" => vec![
            root(&[1]),
            node("plants", table(&["Plant", "Bed"]), &[2]),
            node("gap", NodeKind::Row(cells(&["", "  "])), &[]),
        ],
        "long-virtual-list" => vec![
            root(&[1]),
            node(
                "seeds",
                NodeKind::VirtualList(VirtualList {
                    label: "Seeds".into(),
                    rows: 1_000_001,
                }),
                &[],
            ),
        ],
        "card-outside-column" => vec![root(&[1]), node("plan", card("Plan"), &[])],
        "column-outside-board" => vec![root(&[1]), node("todo", column("To do"), &[])],
        "item-in-board" => vec![
            root(&[1]),
            node("work", board(), &[2]),
            node("north", item("North bed"), &[]),
        ],
        "panel-in-column" => vec![
            root(&[1]),
            node("work", board(), &[2]),
            node("todo", column("To do"), &[3]),
            node("inner", NodeKind::Panel(None), &[]),
        ],
        "unlabeled-column" => vec![
            root(&[1]),
            node("work", board(), &[2]),
            node("todo", column(" "), &[]),
        ],
        "unlabeled-card" => vec![
            root(&[1]),
            node("work", board(), &[2]),
            node("todo", column("To do"), &[3]),
            node("plan", card(""), &[]),
        ],
        "board-without-columns" => vec![root(&[1]), node("work", board(), &[])],
        "card-with-two-menus" => vec![
            root(&[1]),
            node("work", board(), &[2]),
            node("todo", column("To do"), &[3]),
            node("plan", card("Plan"), &[4, 6]),
            node("menu-a", NodeKind::Menu("A".into()), &[5]),
            node("start", menu_item("Start"), &[]),
            node("menu-b", NodeKind::Menu("B".into()), &[7]),
            node("finish", menu_item("Finish"), &[]),
        ],
        "entry-outside-calendar" => vec![root(&[1]), node("standup", standup(), &[])],
        "item-in-calendar" => vec![
            root(&[1]),
            node("schedule", calendar("Schedule", "2026-10-21"), &[2]),
            node("north", item("North bed"), &[]),
        ],
        "unlabeled-calendar" => vec![
            root(&[1]),
            node("schedule", calendar("", "2026-10-21"), &[]),
        ],
        "untitled-entry" => vec![
            root(&[1]),
            node("schedule", calendar("Schedule", "2026-10-21"), &[2]),
            node("standup", entry(" ", "2026-10-21", None), &[]),
        ],
        "bad-calendar-date" => vec![
            root(&[1]),
            node("schedule", calendar("Schedule", "2026-10-32"), &[]),
        ],
        "bad-entry-start" => vec![
            root(&[1]),
            node("schedule", calendar("Schedule", "2026-10-21"), &[2]),
            node("standup", entry("Standup", "2026-10-21 09:00", None), &[]),
        ],
        "checklist" => vec![
            root(&[1, 5]),
            node(
                "chores",
                NodeKind::List(ItemList {
                    label: "Chores".into(),
                    reorder: false,
                    selected: Some("mulch".into()),
                    opens_on_click: false,
                }),
                &[2, 3, 4],
            ),
            node(
                "weed",
                check_item("Weed the beds", Some(false), Some("Overdue")),
                &[],
            ),
            node(
                "mulch",
                NodeKind::Item(Item {
                    color: Some(Color::Green),
                    ..plain_item("Mulch", Some(true))
                }),
                &[],
            ),
            node("plain", check_item("Look around", None, Some("  ")), &[]),
            node("new-chore", name_field("New chore name", ""), &[]),
        ],
        "unknown-selection" => vec![
            root(&[1]),
            node(
                "chores",
                NodeKind::List(ItemList {
                    label: "Chores".into(),
                    reorder: false,
                    selected: Some("missing".into()),
                    opens_on_click: false,
                }),
                &[2],
            ),
            node("weed", check_item("Weed the beds", Some(false), None), &[]),
        ],
        "card-with-checkbox" => vec![
            root(&[1]),
            node("work", board(), &[2]),
            node("todo", column("To do"), &[3]),
            node(
                "plan",
                NodeKind::Card(Item {
                    label: "Plan".into(),
                    detail: None,
                    checked: Some(false),
                    warning: None,
                    color: None,
                    avatar: None,
                    status: None,
                }),
                &[],
            ),
        ],
        "unlabeled-name-field" => vec![root(&[1]), node("new-chore", name_field(" ", ""), &[])],
        "name-field-with-children" => vec![
            root(&[1]),
            node("new-chore", name_field("New chore name", ""), &[2]),
            text("inside"),
        ],
        "mixed-entry-end" => vec![
            root(&[1]),
            node("schedule", calendar("Schedule", "2026-10-21"), &[2]),
            node(
                "standup",
                entry("Standup", "2026-10-21T09:00:00-04:00", Some("2026-10-22")),
                &[],
            ),
        ],
        _ => vec![root(&[])],
    }
}

fn calendar(label: &str, date: &str) -> NodeKind {
    NodeKind::Calendar(Calendar {
        label: label.into(),
        mode: CalendarMode::Week,
        date: date.into(),
    })
}

fn entry(title: &str, start: &str, end: Option<&str>) -> NodeKind {
    NodeKind::Entry(CalendarEntry {
        title: title.into(),
        start: start.into(),
        end: end.map(Into::into),
        color: None,
    })
}

fn standup() -> NodeKind {
    entry("Standup", "2026-10-21T09:00:00-04:00", None)
}

fn item_list(label: &str) -> NodeKind {
    NodeKind::List(ItemList {
        label: label.into(),
        reorder: false,
        selected: None,
        opens_on_click: false,
    })
}

fn board() -> NodeKind {
    NodeKind::Board("Work".into())
}

fn column(label: &str) -> NodeKind {
    NodeKind::BoardColumn(label.into())
}

fn card(label: &str) -> NodeKind {
    NodeKind::Card(Item {
        label: label.into(),
        detail: None,
        checked: None,
        warning: None,
        color: None,
        avatar: None,
        status: None,
    })
}

fn cells(cells: &[&str]) -> Vec<String> {
    cells.iter().map(|cell| (*cell).to_owned()).collect()
}

fn table(titles: &[&str]) -> NodeKind {
    NodeKind::Table(Table {
        label: "Plants".into(),
        columns: titles
            .iter()
            .map(|title| Column {
                id: title.to_lowercase(),
                title: (*title).to_owned(),
                sorted: None,
            })
            .collect(),
    })
}

fn input(label: &str, value: Value) -> NodeKind {
    NodeKind::Input(Input {
        label: label.into(),
        value,
        choices: Vec::new(),
    })
}

fn plain_item(label: &str, checked: Option<bool>) -> Item {
    Item {
        label: label.into(),
        detail: None,
        checked,
        warning: None,
        color: None,
        avatar: None,
        status: None,
    }
}

fn check_item(label: &str, checked: Option<bool>, warning: Option<&str>) -> NodeKind {
    NodeKind::Item(Item {
        label: label.into(),
        detail: None,
        checked,
        warning: warning.map(Into::into),
        color: None,
        avatar: None,
        status: None,
    })
}

fn name_field(label: &str, value: &str) -> NodeKind {
    NodeKind::NameField(NameField {
        label: label.into(),
        value: value.into(),
    })
}

fn item(label: &str) -> NodeKind {
    NodeKind::Item(Item {
        label: label.into(),
        detail: None,
        checked: None,
        warning: None,
        color: None,
        avatar: None,
        status: None,
    })
}

fn menu_item(label: &str) -> NodeKind {
    NodeKind::MenuItem(MenuItem {
        label: label.into(),
        enabled: true,
    })
}

fn form(label: &str) -> NodeKind {
    NodeKind::Form(plugin_sdk::Form {
        label: label.into(),
        submit: "Save".into(),
        required: Vec::new(),
    })
}

/// A form that waits for its input `input` to hold text.
fn requiring(label: &str, input: &str) -> NodeKind {
    NodeKind::Form(plugin_sdk::Form {
        label: label.into(),
        submit: "Save".into(),
        required: vec![input.into()],
    })
}

plugin_sdk::export!(Probe);

/// A speech call, as lines.
fn signals_call(call: &str) -> String {
    let signals = recording_signals::Signals {
        indicator: Some(recording_signals::Position::Bottom),
        sounds: true,
    };
    let (name, id) = call.split_once(':').unwrap_or((call, ""));
    let done = |result: Result<(), Error>| result.map(|()| "ok".to_owned());
    match name {
        "available" => {
            recording_signals::indicator_available().map(|shows| format!("available {shows}"))
        }
        "start" => recording_signals::start(
            &speech::RecordingOptions {
                sources: vec![speech::Source::Microphone],
                model: None,
                microphone: None,
                language: None,
            },
            signals,
        )
        .map(|id| format!("started {id}")),
        "hands-free" => done(recording_signals::hands_free(id)),
        "next" => done(recording_signals::set_next_waiting(id, true)),
        "finish" => done(recording_signals::finish(
            id,
            recording_signals::Outcome::NothingHeard,
        )),
        "preview" => done(recording_signals::preview(signals)),
        other => Ok(format!("no signals call {other}")),
    }
    .unwrap_or_else(|error| describe(&error))
}

fn speech_call(call: &str) -> Vec<String> {
    let (name, rest) = call.split_once(':').unwrap_or((call, ""));
    let lines = match name {
        "models" => speech::models().map(|models| {
            models
                .iter()
                .map(|model| {
                    format!(
                        "model {} {} downloaded={} streaming={}",
                        model.id, model.name, model.downloaded, model.streaming
                    )
                })
                .collect()
        }),
        "microphones" => speech::microphones().map(|microphones| {
            microphones
                .iter()
                .map(|microphone| format!("microphone {} {}", microphone.id, microphone.name))
                .collect()
        }),
        "preferences" => speech::read_preferences().map(|preferences| {
            vec![format!(
                "preferences {:?} {:?} {} {:?}",
                preferences.model,
                preferences.microphone,
                preferences.system_audio,
                preferences.language
            )]
        }),
        "set-preferences" => speech::set_preferences(&speech::Preferences {
            model: Some(rest.to_owned()),
            microphone: None,
            system_audio: true,
            language: Some("en".to_owned()),
        })
        .map(|()| vec!["preferences set".to_owned()]),
        "start" => speech::start(&speech::RecordingOptions {
            sources: vec![speech::Source::Microphone, speech::Source::SystemAudio],
            model: None,
            microphone: None,
            language: None,
        })
        .map(|id| vec![format!("started {id}")]),
        "read" => speech::read_recording(rest).map(|recording| {
            let mut lines = vec![format!(
                "recording {} {:?} {}",
                recording.id, recording.state, recording.elapsed_ms
            )];
            for segment in recording.segments.iter().chain(&recording.pending) {
                lines.push(format!(
                    "segment {:?} {} {} {}",
                    segment.channel, segment.start_ms, segment.end_ms, segment.text
                ));
            }
            lines.extend(
                recording
                    .failure
                    .map(|failure| format!("failure {failure}")),
            );
            lines
        }),
        "stop" => speech::stop(rest).map(|()| vec!["stopped".to_owned()]),
        "cancel" => speech::cancel(rest).map(|()| vec!["cancelled".to_owned()]),
        "forget" => speech::forget(rest).map(|()| vec!["forgotten".to_owned()]),
        "keep-audio" => speech::keep_audio(rest, 7).map(|()| vec!["kept".to_owned()]),
        "save-audio" => {
            let (id, object) = rest.split_once(':').unwrap_or((rest, ""));
            speech::save_audio(id, object).map(|path| vec![format!("saved {path}")])
        }
        "remember" => speech::remember_dictation(rest).map(|()| vec!["remembered".to_owned()]),
        "last-dictation" => speech::last_dictation().map(|text| vec![format!("last {text:?}")]),
        other => Ok(vec![format!("no speech call {other}")]),
    };
    lines.unwrap_or_else(|error| vec![describe(&error)])
}

/// The plugin's global shortcuts, as lines.
fn shortcuts() -> Vec<String> {
    match global_shortcuts::shortcuts() {
        Ok(shortcuts) => shortcuts
            .iter()
            .map(|shortcut| {
                format!(
                    "shortcut {} {} {}",
                    shortcut.id, shortcut.keys, shortcut.registered
                )
            })
            .collect(),
        Err(error) => vec![describe(&error)],
    }
}

/// What a paste or a copy answered.
/// Show the notification `hello`, with the action `wave`.
fn hello() -> Result<(), Error> {
    notifications::notify(&notifications::Notification {
        id: "hello".into(),
        title: "Hello".into(),
        body: String::new(),
        actions: vec![notifications::Action {
            id: "wave".into(),
            label: "Wave".into(),
        }],
    })
}

fn answered(result: Result<(), Error>) -> String {
    match result {
        Ok(()) => "ok".to_owned(),
        Err(error) => describe(&error),
    }
}

fn pasted(result: Result<(), Error>) -> String {
    match result {
        Ok(()) => "pasted".to_owned(),
        Err(error) => describe(&error),
    }
}

/// Show `labels` in the menu bar: the first a submenu holding the rest.
fn menu(labels: &str) -> String {
    let mut labels = labels.split(',');
    let mut entries = Vec::new();
    if let Some(first) = labels.next() {
        entries.push(menu_bar::Entry {
            id: "menu".to_owned(),
            kind: menu_bar::EntryKind::Submenu,
            label: first.to_owned(),
            enabled: true,
            checked: None,
            parent: None,
        });
    }
    for (index, label) in labels.enumerate() {
        entries.push(menu_bar::Entry {
            id: format!("item-{index}"),
            kind: menu_bar::EntryKind::Item,
            label: label.to_owned(),
            enabled: true,
            checked: Some(index == 0),
            parent: Some("menu".to_owned()),
        });
    }
    match menu_bar::set_entries(&entries) {
        Ok(()) => format!("menu {}", entries.len()),
        Err(error) => describe(&error),
    }
}

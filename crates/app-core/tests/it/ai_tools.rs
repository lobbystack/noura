//! Seam 1: tools in AI chats. Noura runs every call the model asks for
//! itself, writes each to the chat, and carries its result back to the
//! model in the same run, written to the chat before the next request
//! leaves. A plain chat offers Noura's bare file and shell tools, and
//! reaches plugins' tools through them (see `plugin_tools`). While a chat asks before changes, a call to a tool
//! that may change the workspace waits for Noura's prompt: it runs only
//! once you allow it, and a denial, Stop or another workspace keeps it
//! from running. A plain chat starts in Auto mode, where such changes
//! run without a prompt.

use crate::support;
use std::{sync::Arc, time::Duration};

use app_core::{ActivityState, App, PluginAction, PluginEvent, PluginPlace};
use local_core::AiToolCall;
use support::{
    FakeSystem, Fixture,
    ai::{self, FakeProvider},
    plugins,
};

/// Press the probe's button `node` on its page `hello`, and return the
/// lines its `events` page added.
fn press(app: &mut App, node: &str) -> Vec<String> {
    let events = "plugin:chatter:events";
    let seen = plugins::texts(app, events).unwrap().len();
    app.send_plugin_event(
        &PluginPlace::Page("plugin:chatter:hello".to_owned()),
        &PluginEvent::Pressed(node.to_owned()),
    );
    support::settle(app);
    plugins::texts(app, events).unwrap()[seen..].to_vec()
}

/// The ID that follows `prefix` in `line`.
fn id_after<'a>(line: &'a str, prefix: &str) -> &'a str {
    let rest = &line[line.find(prefix).expect(prefix) + prefix.len()..];
    rest.split_whitespace().next().unwrap()
}

/// The probe's chat run `run` once its line starts with `status`, as
/// `read-run` writes it.
fn run_line(app: &mut App, run: &str, status: &str, until: impl Fn(&str) -> bool) -> String {
    let wanted = format!("hello ai run {run} RunStatus::{status} message");
    let mut line = String::new();
    for _ in 0..400 {
        line = press(app, &format!("ai:read-run:{run}"))
            .pop()
            .unwrap_or_default();
        if line.starts_with(&wanted) && until(&line) {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    line
}

/// The probe set up to chat as the plugin `chatter`, with the provider
/// Local, in a new chat: the app, the provider's ID and the chat.
fn chatter(
    fixture: &Fixture,
    provider: &Arc<FakeProvider>,
) -> Option<(App, plugins::PluginFolder, String, String)> {
    let mut app = fixture.app_with(FakeSystem::new());
    let probe = plugins::folder_for(
        "probe_plugin",
        "chatter",
        &["name = \"views\"", "name = \"ai\""],
    )?;
    app.set_ai_client(provider.clone());
    plugins::install_and_enable(&mut app, probe.path(), "chatter");
    let id = app
        .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    let created = press(&mut app, "ai:create-chat");
    let chat = id_after(&created[0], "hello ai chat ").to_owned();
    Some((app, probe, id, chat))
}

/// Noura runs a plain chat's tool calls itself (ADR 0010): the tools a
/// plugin names with its request don't reach the model, Noura's do, and
/// the plugin's own results are refused while the run goes on without it.
#[test]
fn noura_runs_a_plain_chat_s_calls_and_carries_their_results_to_the_model() {
    let fixture = Fixture::new(&[("Notes/Garden.md", b"Tomatoes.\n")]);
    let provider = FakeProvider::new();
    let Some((mut app, _probe, id, chat)) = chatter(&fixture, &provider) else {
        return;
    };

    let sent = press(
        &mut app,
        &format!("ai:send-with-tool:{chat}:{id}:List my notes"),
    );
    let run = id_after(&sent[0], "hello ai run ").to_owned();
    plugins::wait_until(&mut app, "the request leaves", |_| {
        provider.requests().len() == 1
    });
    assert_eq!(provider.requests()[0].tools, ai::chat_tools(&[]));

    provider.say(0, "Let me look.");
    provider.call_tools(
        0,
        vec![AiToolCall {
            call_id: "call_1".into(),
            name: "list".into(),
            arguments: serde_json::json!({ "folder": "Notes" }),
        }],
    );
    plugins::wait_until(&mut app, "the next request leaves", |_| {
        provider.requests().len() == 2
    });
    let result = ai::tool_result(&mut app, &fixture.root, "call_1");
    assert_eq!(
        provider.requests()[1].messages,
        [
            "user: List my notes".to_owned(),
            "assistant: Let me look. | call call_1 list {\"folder\":\"Notes\"}".to_owned(),
            format!("tool: result call_1 {result}"),
        ]
    );
    let refused = press(
        &mut app,
        &format!("ai:answer-tools:{run}:{{\"echoed\":\"hi\"}}"),
    );
    assert!(
        refused[0].contains("Noura runs an Orb's tool calls itself."),
        "{refused:?}"
    );
    let refused = press(&mut app, &format!("ai:run-tools:{run}"));
    assert!(
        refused[0].contains("Noura runs an Orb's tool calls itself."),
        "{refused:?}"
    );

    provider.say(1, "One note: Garden.");
    provider.finish(1);
    let line = run_line(&mut app, &run, "Completed", |line| {
        line.contains("calls []")
    });
    assert!(line.ends_with("calls [] text One note: Garden."), "{line}");
    assert_eq!(provider.requests().len(), 2);
}

/// Reasoning that came with an answer's tool calls goes back with their
/// results, at the start of the answer, as Anthropic requires within a
/// tool-use turn.
#[test]
fn the_reasoning_behind_a_tool_call_goes_back_with_its_result() {
    let fixture = Fixture::new(&[]);
    let provider = FakeProvider::new();
    let Some((mut app, _probe, id, chat)) = chatter(&fixture, &provider) else {
        return;
    };
    press(&mut app, &format!("ai:send:{chat}:{id}:List my notes"));
    plugins::wait_until(&mut app, "the request leaves", |_| {
        provider.requests().len() == 1
    });

    provider.say(0, "Let me look.");
    provider.think(
        0,
        vec![local_core::AiContentPart::Thought {
            kind: "ollama".into(),
            signature: Some("sig-1".into()),
            text: Some("List them.".into()),
            block: None,
            call_id: None,
        }],
    );
    provider.call_tools(
        0,
        vec![AiToolCall {
            call_id: "call_1".into(),
            name: "list".into(),
            arguments: serde_json::json!({}),
        }],
    );
    plugins::wait_until(&mut app, "the next request leaves", |_| {
        provider.requests().len() == 2
    });
    assert_eq!(
        provider.requests()[1].messages[1],
        "assistant: thought ollama sig-1 | Let me look. | call call_1 list {}"
    );
    // The reasoning never reaches the chat's files.
    for (_, text) in ai::chat_files(&fixture.root) {
        assert!(
            !text.contains("sig-1") && !text.contains("List them."),
            "{text}"
        );
    }
}

#[test]
fn a_call_to_a_tool_the_run_didn_t_offer_fails_without_a_prompt() {
    let fixture = Fixture::new(&[]);
    let provider = FakeProvider::new();
    let Some((mut app, _probe, id, chat)) = chatter(&fixture, &provider) else {
        return;
    };

    // A plain chat doesn't offer the memory tool, and the model asks for
    // it anyway.
    press(&mut app, &format!("ai:send:{chat}:{id}:Remember this"));
    plugins::wait_until(&mut app, "the request leaves", |_| {
        provider.requests().len() == 1
    });
    assert!(
        !provider.requests()[0]
            .tools
            .contains(&"remember".to_owned())
    );
    provider.call_tools(
        0,
        vec![AiToolCall {
            call_id: "call_1".into(),
            name: "remember".into(),
            arguments: serde_json::json!({ "text": "Water the tomatoes" }),
        }],
    );
    plugins::wait_until(&mut app, "the model hears so", |_| {
        provider.requests().len() == 2
    });
    assert_eq!(app.ai_tool_prompt(), None, "Noura asks about nothing");
    let result = ai::tool_result(&mut app, &fixture.root, "call_1");
    assert_eq!(result["error"]["code"], "tool-not-found", "{result}");
}

/// The Chat plugin on, with the provider Local set up.
/// The app comes first, so it closes before its folders go.
struct Tooled {
    app: App,
    provider: Arc<FakeProvider>,
    id: String,
    _chat: plugins::PluginFolder,
    fixture: Fixture,
}

impl Tooled {
    fn new() -> Option<Self> {
        let fixture = Fixture::new(&[("Notes/Garden.md", b"Tomatoes.\n")]);
        let mut app = fixture.app_with(FakeSystem::new());
        let provider = FakeProvider::new();
        let chat = ai::with_ai(&mut app, &provider)?;
        let id = app
            .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
        // These tests watch the prompt, which a plain chat shows before a
        // change while it asks before changes.
        app.set_ai_asks_before_changes(true).unwrap();
        support::settle(&mut app);
        Some(Self {
            app,
            provider,
            id,
            _chat: chat,
            fixture,
        })
    }

    /// [`Tooled::new`] in Auto mode, as a plain chat starts: it asks
    /// before no change.
    fn without_asking() -> Option<Self> {
        let mut tooled = Self::new()?;
        tooled.app.set_ai_asks_before_changes(false).unwrap();
        Some(tooled)
    }

    /// Send `text` from the AI page and wait for request `index` to leave.
    fn send(&mut self, text: &str, index: usize) {
        ai::send(&mut self.app, text, &self.id);
        self.wait_for_request(index);
    }

    fn wait_for_request(&mut self, index: usize) {
        let provider = self.provider.clone();
        ai::wait_until(&mut self.app, &format!("request {index} leaves"), |_| {
            provider.requests().len() > index
        });
    }

    /// End request `index` with one call to the tool `name`.
    fn call(&self, index: usize, call: &str, name: &str, arguments: serde_json::Value) {
        self.provider.call_tools(
            index,
            vec![AiToolCall {
                call_id: call.into(),
                name: name.into(),
                arguments,
            }],
        );
    }

    /// End request `index` with a call that writes the note Water the
    /// tomatoes.
    fn write_note(&self, index: usize, call: &str) {
        self.call(
            index,
            call,
            "write",
            serde_json::json!({
                "path": NOTE_PATH,
                "content": "status: todo\n",
            }),
        );
    }

    fn note_file(&self) -> String {
        String::from_utf8(self.fixture.read(NOTE_PATH)).unwrap()
    }

    fn has_note(&self) -> bool {
        self.fixture.exists(NOTE_PATH)
    }

    fn result(&mut self, call: &str) -> serde_json::Value {
        ai::tool_result(&mut self.app, &self.fixture.root, call)
    }

    fn call_file(&mut self, call: &str) -> String {
        ai::tool_message(&mut self.app, &self.fixture.root, "tool-call", call)
    }

    /// The tool-call message of `call`, once its status is `status`.
    fn call_ending(&mut self, call: &str, status: &str) -> String {
        let root = self.fixture.root.clone();
        let read = |root: &std::path::Path| {
            ai::message_files(root).into_iter().find(|text| {
                ai::frontmatter(text, "kind").as_deref() == Some("tool-call")
                    && ai::frontmatter(text, "tool_call_id").as_deref() == Some(call)
                    && ai::frontmatter(text, "status").as_deref() == Some(status)
            })
        };
        ai::wait_until(&mut self.app, &format!("{call} is {status}"), |_| {
            read(&root).is_some()
        });
        read(&root).unwrap()
    }
}

const NOTE_PATH: &str = "Notes/Water the tomatoes.md";

#[test]
fn with_asking_off_the_model_writes_and_edits_a_note_without_a_prompt() {
    let Some(mut tooled) = Tooled::without_asking() else {
        return;
    };
    tooled.send("Add a note to water the tomatoes, then mark it done", 0);
    tooled.write_note(0, "call_1");
    let created = tooled.result("call_1");
    assert_eq!(
        tooled.app.ai_tool_prompt(),
        None,
        "Noura asks about nothing"
    );
    assert_eq!(created["path"], NOTE_PATH, "{created}");
    assert_eq!(created["created"], true, "{created}");
    assert!(tooled.note_file().contains("status: todo"));

    tooled.wait_for_request(1);
    tooled.call(
        1,
        "call_2",
        "edit",
        serde_json::json!({
            "path": NOTE_PATH,
            "edits": [{ "oldText": "status: todo", "newText": "status: done" }],
        }),
    );
    let edited = tooled.result("call_2");
    assert_eq!(edited["path"], NOTE_PATH, "{edited}");
    assert!(tooled.note_file().contains("status: done"));
    assert_eq!(tooled.app.ai_tool_prompt(), None);
    tooled.wait_for_request(2);
    tooled.provider.say(2, "Done.");
    tooled.provider.finish(2);
    // The chat still shows each call the AI made, and Undo run under the
    // run, which changed a file.
    ai::wait_until(&mut tooled.app, "the answer ends", |app| {
        ai::lines(app).contains(&"md: Done.".to_owned()) && ai::buttons(app) == ["Undo run"]
    });
    assert_eq!(
        ai::activities(&tooled.app),
        [
            (format!("Created {NOTE_PATH}"), ActivityState::Done),
            (format!("Edited {NOTE_PATH}"), ActivityState::Done),
        ]
    );
}

#[test]
fn a_plain_chat_starts_in_auto_mode() {
    let fixture = Fixture::new(&[]);
    let app = fixture.app_with(FakeSystem::new());
    // Auto: a change you can undo, such as a new note, runs without a
    // prompt, as the test with asking off shows.
    assert!(!app.ai_asks_before_changes());
}

#[test]
fn asking_before_changes_runs_a_read_only_tool_without_a_prompt_and_a_write_asks() {
    let Some(mut tooled) = Tooled::new() else {
        return;
    };
    assert!(tooled.app.ai_asks_before_changes());
    tooled.send("What's in my garden note?", 0);
    tooled.call(
        0,
        "call_1",
        "read",
        serde_json::json!({ "path": "Notes/Garden.md" }),
    );
    let read = tooled.result("call_1");
    assert_eq!(read["body"], "Tomatoes.\n", "{read}");
    assert_eq!(
        tooled.app.ai_tool_prompt(),
        None,
        "Noura asks about nothing"
    );
    tooled.wait_for_request(1);

    // A tool that changes the workspace still asks.
    tooled.write_note(1, "call_2");
    let prompt = ai::tool_prompt(&mut tooled.app);
    assert_eq!(prompt.tool, "write");
    assert_eq!(prompt.heading, format!("Change {NOTE_PATH}"));
    assert!(!tooled.has_note());
}

#[test]
fn turning_asking_off_runs_the_call_the_prompt_waits_on() {
    let Some(mut tooled) = Tooled::new() else {
        return;
    };
    tooled.send("Add a note to water the tomatoes", 0);
    tooled.write_note(0, "call_1");
    ai::tool_prompt(&mut tooled.app);
    assert!(!tooled.has_note());

    tooled.app.set_ai_asks_before_changes(false).unwrap();
    let created = tooled.result("call_1");
    assert_eq!(created["path"], NOTE_PATH, "{created}");
    assert!(tooled.has_note());
    assert_eq!(tooled.app.ai_tool_prompt(), None);
}

#[test]
fn the_model_writes_and_edits_a_note_once_you_allow_each_call() {
    let Some(mut tooled) = Tooled::new() else {
        return;
    };
    tooled.send("Add a note to water the tomatoes, then mark it done", 0);
    let offered = tooled.provider.requests()[0].tools.clone();
    for tool in ai::NOTE_TOOLS {
        assert!(offered.contains(&tool.to_owned()), "{tool}: {offered:?}");
    }
    assert!(
        !offered.iter().any(|tool| tool.starts_with("tasks__")),
        "{offered:?}"
    );

    tooled.write_note(0, "call_1");
    let prompt = ai::tool_prompt(&mut tooled.app);
    assert_eq!(prompt.tool, "write");
    assert_eq!(prompt.plugin_id, "noura");
    assert_eq!(prompt.plugin_name, "Noura");
    assert_eq!(prompt.heading, format!("Change {NOTE_PATH}"));
    assert!(!tooled.has_note(), "nothing runs before you allow it");
    tooled.app.answer_ai_tool(&prompt, true);

    let created = tooled.result("call_1");
    assert_eq!(created["path"], NOTE_PATH, "{created}");
    assert!(tooled.note_file().contains("status: todo"));

    tooled.wait_for_request(1);
    let carried = tooled.provider.requests()[1].messages.clone();
    assert_eq!(
        carried[0],
        "user: Add a note to water the tomatoes, then mark it done"
    );
    assert!(carried[1].starts_with("assistant: call call_1 write"));
    assert!(
        carried[2].starts_with("tool: result call_1 {"),
        "{carried:?}"
    );
    tooled.call(
        1,
        "call_2",
        "edit",
        serde_json::json!({
            "path": NOTE_PATH,
            "edits": [{ "oldText": "status: todo", "newText": "status: done" }],
        }),
    );
    let prompt = ai::tool_prompt(&mut tooled.app);
    assert_eq!(prompt.tool, "edit");
    tooled.app.answer_ai_tool(&prompt, true);

    let edited = tooled.result("call_2");
    assert_eq!(edited["path"], NOTE_PATH, "{edited}");
    assert!(tooled.note_file().contains("status: done"));
    tooled.wait_for_request(2);
    tooled.provider.say(2, "Done.");
    tooled.provider.finish(2);
    ai::wait_until(&mut tooled.app, "the answer ends", |app| {
        ai::lines(app).contains(&"md: Done.".to_owned()) && ai::buttons(app) == ["Undo run"]
    });
}

#[test]
fn a_denied_call_never_runs_and_the_model_hears_so() {
    let Some(mut tooled) = Tooled::new() else {
        return;
    };
    tooled.send("Add a note to water the tomatoes", 0);
    tooled.write_note(0, "call_1");
    let prompt = ai::tool_prompt(&mut tooled.app);
    tooled.app.answer_ai_tool(&prompt, false);

    assert_eq!(
        tooled.result("call_1"),
        serde_json::json!({ "denied": true })
    );
    tooled.call_ending("call_1", "completed");
    assert!(!tooled.has_note());
    // The model hears the denial and answers again.
    tooled.wait_for_request(1);
    assert_eq!(tooled.app.ai_tool_prompt(), None);
    assert_eq!(
        tooled.provider.requests()[1].messages[2],
        "tool: result call_1 {\"denied\":true}"
    );
}

#[test]
fn stop_while_noura_asks_denies_the_call_and_ends_the_run() {
    let Some(mut tooled) = Tooled::new() else {
        return;
    };
    tooled.send("Add a note to water the tomatoes", 0);
    tooled.write_note(0, "call_1");
    ai::tool_prompt(&mut tooled.app);
    ai::wait_until(&mut tooled.app, "the call waits for you", |app| {
        ai::activities(app) == [(format!("Writing {NOTE_PATH}"), ActivityState::Waiting)]
    });

    ai::stop(&mut tooled.app);

    assert_eq!(
        tooled.result("call_1"),
        serde_json::json!({ "denied": true })
    );
    ai::wait_until(&mut tooled.app, "the chat takes a message again", |app| {
        ai::buttons(app).is_empty() && app.ai_tool_prompt().is_none()
    });
    assert!(!tooled.has_note());
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(tooled.provider.requests().len(), 1, "no request follows");
}

#[test]
fn opening_another_workspace_while_noura_asks_denies_the_call() {
    let Some(mut tooled) = Tooled::new() else {
        return;
    };
    tooled.send("Add a note to water the tomatoes", 0);
    tooled.write_note(0, "call_1");
    ai::tool_prompt(&mut tooled.app);

    let other = tooled.fixture.outside();
    tooled.app.open_folder(other.clone());
    let other = other.canonicalize().unwrap();
    ai::wait_until(&mut tooled.app, "the other workspace opens", |app| {
        app.workspace().is_some_and(|workspace| {
            std::path::Path::new(workspace.root()).canonicalize().ok() == Some(other.clone())
        })
    });

    assert_eq!(tooled.app.ai_tool_prompt(), None);
    assert_eq!(
        tooled.result("call_1"),
        serde_json::json!({ "denied": true })
    );
    assert!(!tooled.has_note());
    assert_eq!(tooled.provider.requests().len(), 1);
}

#[test]
fn the_call_is_on_disk_in_progress_before_it_runs_and_its_result_after() {
    let Some(mut tooled) = Tooled::new() else {
        return;
    };
    tooled.send("Add a note to water the tomatoes", 0);
    tooled.write_note(0, "call_1");
    let prompt = ai::tool_prompt(&mut tooled.app);

    let call = tooled.call_file("call_1");
    assert_eq!(
        ai::frontmatter(&call, "status").as_deref(),
        Some("in-progress")
    );
    assert_eq!(
        ai::frontmatter(&call, "tool_name").as_deref(),
        Some("write")
    );
    assert!(
        !ai::message_files(&tooled.fixture.root)
            .iter()
            .any(|text| ai::frontmatter(text, "kind").as_deref() == Some("tool-result")),
        "no result before the call runs"
    );

    tooled.app.answer_ai_tool(&prompt, true);
    tooled.result("call_1");
    assert!(tooled.has_note());
    tooled.call_ending("call_1", "completed");
}

#[test]
fn a_tool_write_with_a_stale_revision_fails_and_keeps_the_file() {
    let Some(mut tooled) = Tooled::new() else {
        return;
    };
    tooled.send("Add a note to water the tomatoes, then mark it done", 0);
    tooled.write_note(0, "call_1");
    let prompt = ai::tool_prompt(&mut tooled.app);
    tooled.app.answer_ai_tool(&prompt, true);
    tooled.result("call_1");

    // Another app changes the note after the model wrote it.
    let edited = tooled
        .note_file()
        .replace("status: todo", "status: in-progress");
    std::fs::write(tooled.fixture.root.join(NOTE_PATH), &edited).unwrap();
    tooled.wait_for_request(1);
    tooled.call(
        1,
        "call_2",
        "edit",
        serde_json::json!({
            "path": NOTE_PATH,
            "edits": [{ "oldText": "status: todo", "newText": "status: done" }],
        }),
    );
    let prompt = ai::tool_prompt(&mut tooled.app);
    tooled.app.answer_ai_tool(&prompt, true);

    let refused = tooled.result("call_2");
    assert_eq!(refused["error"]["code"], "file_changed", "{refused}");
    let call = tooled.call_ending("call_2", "failed");
    assert_eq!(
        ai::frontmatter(&call, "error_code").as_deref(),
        Some("file_changed")
    );
    assert_eq!(tooled.note_file(), edited, "the outside edit stays");
}

/// The files under the chat's folders whose `kind` is `kind`, once one has
/// `status`.
fn message_with(app: &mut App, root: &std::path::Path, kind: &str, status: &str) -> String {
    let find = |root: &std::path::Path| {
        ai::message_files(root).into_iter().find(|text| {
            ai::frontmatter(text, "kind").as_deref() == Some(kind)
                && ai::frontmatter(text, "status").as_deref() == Some(status)
        })
    };
    ai::wait_until(app, &format!("a {kind} is {status}"), |_| {
        find(root).is_some()
    });
    find(root).unwrap()
}

#[test]
fn turning_off_a_plugin_mid_answer_ends_the_run_as_interrupted_and_keeps_its_files() {
    let Some(mut tooled) = Tooled::new() else {
        return;
    };
    tooled.send("Add a note to water the tomatoes", 0);
    tooled.write_note(0, "call_1");
    let prompt = ai::tool_prompt(&mut tooled.app);
    tooled.app.answer_ai_tool(&prompt, true);
    tooled.result("call_1");
    tooled.wait_for_request(1);
    tooled.provider.say(1, "I added");
    ai::wait_until(&mut tooled.app, "the answer streams", |app| {
        ai::lines(app).contains(&"md: I added".to_owned())
    });

    assert!(
        tooled
            .app
            .act_on_plugin("chat", PluginAction::SetEnabled(false))
    );
    support::settle(&mut tooled.app);

    let answer = message_with(
        &mut tooled.app,
        &tooled.fixture.root,
        "assistant",
        "interrupted",
    );
    assert_eq!(
        ai::frontmatter(&answer, "error_code").as_deref(),
        Some("plugin-disabled")
    );
    assert!(answer.ends_with("\nI added\n"), "{answer}");
    assert!(
        tooled.provider.cancelled(1),
        "the provider saw the request end"
    );
    assert!(tooled.has_note(), "the note it made stays");
}

#[test]
fn turning_off_a_plugin_while_its_call_waits_interrupts_the_call_and_never_runs_it() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app_with(FakeSystem::new());
    let provider = FakeProvider::new();
    let Some(probe) = plugins::folder_for(
        "probe_plugin",
        "echoer",
        &["name = \"views\"", "name = \"tools\""],
    ) else {
        return;
    };
    plugins::install_and_enable(&mut app, probe.path(), "echoer");
    let Some(_chat) = ai::with_ai(&mut app, &provider) else {
        return;
    };
    let id = app
        .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app.set_ai_asks_before_changes(true).unwrap();
    support::settle(&mut app);
    ai::send(&mut app, "Add a note to water the tomatoes", &id);
    ai::wait_until(&mut app, "the request leaves", |_| {
        provider.requests().len() == 1
    });
    // Plain chats do not offer plugin tools.
    let offered = &provider.requests()[0].tools;
    assert!(
        !offered.iter().any(|tool| tool.starts_with("echoer__")),
        "{offered:?}"
    );
    provider.call_tools(
        0,
        vec![AiToolCall {
            call_id: "call_1".into(),
            name: "write".into(),
            arguments: serde_json::json!({
                "path": NOTE_PATH,
                "content": "status: todo\n",
            }),
        }],
    );
    let prompt = ai::tool_prompt(&mut app);
    assert_eq!(prompt.plugin_id, "noura");

    assert!(app.act_on_plugin("chat", PluginAction::SetEnabled(false)));
    support::settle(&mut app);

    let call = message_with(&mut app, &fixture.root, "tool-call", "interrupted");
    assert_eq!(
        ai::frontmatter(&call, "error_code").as_deref(),
        Some("plugin-disabled")
    );
    let result = ai::tool_result(&mut app, &fixture.root, "call_1");
    assert_eq!(result["error"]["code"], "plugin-disabled", "{result}");
    assert_eq!(app.ai_tool_prompt(), None);
    assert!(!fixture.exists(NOTE_PATH));
    assert_eq!(provider.requests().len(), 1, "no request follows");
}

/// Chat has no tool of the Tasks plugin. It makes a task by writing its
/// Markdown file, as the bundled format guide tells it to, and Undo run
/// takes the task away again.
#[test]
fn a_plain_chat_makes_a_task_by_writing_its_file() {
    const TASK_PATH: &str = "Tasks/Water the tomatoes.md";
    let Some(mut tooled) = Tooled::without_asking() else {
        return;
    };
    tooled.send("Add a task to water the tomatoes", 0);
    tooled.call(
        0,
        "call_1",
        "write",
        serde_json::json!({
            "path": TASK_PATH,
            "content": "---\ntype: task\nstatus: todo\ndue: 2026-12-26\n---\n",
        }),
    );
    let created = tooled.result("call_1");
    assert_eq!(created["created"], true, "{created}");
    tooled.wait_for_request(1);
    tooled.provider.say(1, "I added Water the tomatoes.");
    tooled.provider.finish(1);
    ai::wait_until(&mut tooled.app, "the answer ends", |app| {
        ai::buttons(app) == ["Undo run"]
    });
    assert_eq!(
        ai::activities(&tooled.app),
        [(format!("Created {TASK_PATH}"), ActivityState::Done)]
    );
    let bytes = tooled.fixture.read(TASK_PATH);
    let workspace_format::ParsedMarkdown::Managed(task) =
        workspace_format::parse_markdown(TASK_PATH, &bytes)
    else {
        panic!("the file isn't a task");
    };
    assert_eq!(task.object_type, "task");
    assert!(task.id.starts_with("task_"), "{}", task.id);
}

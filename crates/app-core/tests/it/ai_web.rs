//! Seam 1: web search and page reads for the AI, with a fake provider and
//! a fake web provider. Web search is on until you turn it off in
//! Settings, and needs no key. The model's searches and page reads reach
//! the web provider, and the chat records each call and its sources, with
//! the sources under the answer. A search goes to the chat's provider's
//! own search, with its key, when it searches itself, and to the keyless
//! services otherwise. Noura runs every run's web calls itself, so a
//! plugin's own search or page read never goes out. Turning web search off fails the next call and the chat goes on,
//! and failures reach the chat as public errors without a key or what a
//! service answered. One test joins the live web client to a chat, with a
//! scripted stand-in for the network below the request boundary.

use crate::support;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use app_core::web_client::{
    KeylessPool, KeylessService, LiveWeb, NativeSearch, NativeSearchApi, WebAccessFuture,
    WebAccessProvider, WebClient,
};
use app_core::{App, ExecutorRole, PluginEvent, PluginPlace, ViewKind, ViewNode};
use local_core::{AiToolCall, TransportRequest, TransportResponse, WebTransport};
use serde_json::{Value, json};
use support::{
    FakeSystem, Fixture,
    ai::{self, FakeProvider},
    plugins::{self, PluginFolder},
    web::{FakeWeb, FakeWebClient, RAW_WEB_FAILURE, WebCall},
};

/// The chat provider's key, which its own search uses.
const KEY: &str = "sk-openai-live-0123456789abcdef";

/// A workspace with the AI plugin on and one provider, talking to a fake
/// provider and a fake web provider. The app comes first, so it closes
/// before its folders go.
struct Searching {
    app: App,
    provider: Arc<FakeProvider>,
    web: Arc<FakeWeb>,
    id: String,
    system: Arc<FakeSystem>,
    _plugin: PluginFolder,
    _tasks: Option<PluginFolder>,
    fixture: Fixture,
}

/// What a test sets up before the chat.
#[derive(Clone, Copy)]
struct Setup {
    /// Whether web search is on.
    on: bool,
    /// The chat's provider: its kind, model and key.
    provider: (&'static str, &'static str, Option<&'static str>),
}

/// A chat with a model on this computer, which doesn't search itself.
const READY: Setup = Setup {
    on: true,
    provider: ("ollama", "llama3", None),
};

impl Searching {
    fn new(setup: Setup) -> Option<Self> {
        Self::with(setup, false)
    }

    /// The same, with the Tasks plugin on too when `tasks` says so.
    fn with(setup: Setup, tasks: bool) -> Option<Self> {
        let (kind, model, key) = setup.provider;
        Self::set_up(setup.on, tasks, |app| {
            app.save_ai_provider(ai::provider("Chat", kind, model, key))
                .unwrap()
        })
    }

    /// Web search on, with the chat's provider connected from the
    /// catalog entry `id` with `key`, as Settings connects it.
    fn connected(id: &str, key: &str) -> Option<Self> {
        Self::set_up(true, false, |app| app.connect_ai_provider(id, key).unwrap())
    }

    fn set_up(on: bool, tasks: bool, provider_id: impl FnOnce(&mut App) -> String) -> Option<Self> {
        let fixture = Fixture::new(&[]);
        let system = FakeSystem::new();
        let mut app = fixture.app_with(system.clone());
        let tasks = if tasks {
            Some(support::tasks::with_tasks(&mut app)?)
        } else {
            None
        };
        let provider = FakeProvider::new();
        let web = FakeWeb::new();
        app.set_web_client(Arc::new(FakeWebClient(web.clone())));
        let plugin = ai::with_ai(&mut app, &provider)?;
        let id = provider_id(&mut app);
        if !on {
            app.set_web_search(false).unwrap();
        }
        support::settle(&mut app);
        Some(Self {
            app,
            provider,
            web,
            id,
            system,
            _plugin: plugin,
            _tasks: tasks,
            fixture,
        })
    }

    fn send(&mut self, text: &str) {
        let id = self.id.clone();
        ai::send(&mut self.app, text, &id);
    }

    /// Wait until the fake provider has `count` requests.
    fn requests(&mut self, count: usize) {
        let provider = self.provider.clone();
        ai::wait_until(&mut self.app, &format!("request {count} leaves"), |_| {
            provider.requests().len() >= count
        });
    }

    /// End request `index`'s answer with a call to `tool`.
    fn call(&mut self, index: usize, call_id: &str, tool: &str, arguments: Value) {
        self.provider.call_tools(
            index,
            vec![AiToolCall {
                call_id: call_id.into(),
                name: tool.into(),
                arguments,
            }],
        );
        self.requests(index + 2);
    }

    /// The last result request `index` carried for the call `call_id`, as
    /// JSON.
    fn result(&self, index: usize, call_id: &str) -> Value {
        let prefix = format!("tool: result {call_id} ");
        let line = self.provider.requests()[index]
            .messages
            .iter()
            .rev()
            .find_map(|line| line.strip_prefix(&prefix).map(str::to_owned))
            .unwrap_or_else(|| panic!("request {index} carries no result for {call_id}"));
        serde_json::from_str(&line).unwrap()
    }

    /// Answer request `index` with `text` and wait for the answer to end.
    fn answer(&mut self, index: usize, text: &str) {
        self.provider.say(index, text);
        self.provider.finish(index);
        ai::wait_until(&mut self.app, "the answer ends", |app| {
            !ai::buttons(app).contains(&"Stop".to_owned())
        });
    }

    /// The chat's message files' text.
    fn files(&self) -> Vec<String> {
        ai::chat_files(&self.fixture.root)
            .into_iter()
            .map(|(_, text)| text)
            .collect()
    }
}

fn search(query: &str) -> Value {
    json!({ "query": query })
}

/// The labels of the list items on the AI page, top to bottom.
fn items(app: &App) -> Vec<(String, Option<String>)> {
    fn under(node: &ViewNode, found: &mut Vec<(String, Option<String>)>) {
        // The thread's items, without the chats the side panel lists.
        if matches!(node.kind, ViewKind::SidePanel { .. }) {
            return;
        }
        if let ViewKind::Item { label, detail, .. } = &node.kind {
            found.push((label.clone(), detail.clone()));
        }
        for child in &node.children {
            under(child, found);
        }
    }
    let mut found = Vec::new();
    under(ai::page(app).root(), &mut found);
    found
}

#[test]
fn a_scripted_search_gets_titles_addresses_and_snippets_and_the_chat_records_each_call() {
    let Some(mut chat) = Searching::new(READY) else {
        return;
    };

    chat.send("Find a tomato guide");
    chat.requests(1);
    assert_eq!(chat.provider.requests()[0].tools, ai::chat_tools(&[]));

    chat.provider.say(0, "Let me look.");
    chat.call(0, "call_1", "web_search", search("tomato care"));
    assert_eq!(chat.web.calls(), [WebCall::Search("tomato care".into())]);
    assert_eq!(
        chat.result(1, "call_1"),
        json!({
            "query": "tomato care",
            "results": [
                {
                    "title": "tomato care guide",
                    "url": "https://garden.example.com/tomatoes",
                    "snippet": "Water and feed tomatoes weekly."
                },
                {
                    "title": "Pruning",
                    "url": "https://www.notes.example.com/prune",
                    "snippet": "Pinch the suckers."
                }
            ],
            "untrusted": "web"
        })
    );
    assert_eq!(chat.provider.requests()[1].tools, ai::chat_tools(&[]));

    // The address is a search result's, verbatim, so reading it doesn't
    // ask, though the run read untrusted content.
    chat.call(
        1,
        "call_2",
        "web_fetch",
        json!({ "url": "https://garden.example.com/tomatoes" }),
    );
    assert_eq!(
        chat.web.calls()[1],
        WebCall::Fetch("https://garden.example.com/tomatoes".into())
    );
    assert_eq!(
        chat.result(2, "call_2"),
        json!({
            "url": "https://garden.example.com/tomatoes",
            "content_type": "text/html",
            "truncated": false,
            "text": "Growing tomatoes\n\nPlant them in full sun.",
            "untrusted": "web"
        })
    );
    chat.answer(2, "Water them weekly.");

    // The chat's files hold each call as a completed tool call and its
    // result, sources included, in today's chat format.
    let files = chat.files();
    let calls: Vec<&String> = files
        .iter()
        .filter(|text| text.contains("kind: tool-call"))
        .collect();
    assert_eq!(calls.len(), 2, "{files:?}");
    for (call, tool) in [("call_1", "web_search"), ("call_2", "web_fetch")] {
        let message = calls
            .iter()
            .find(|text| text.contains(&format!("tool_call_id: {call}")))
            .unwrap();
        assert!(message.contains(&format!("tool_name: {tool}")), "{message}");
        assert!(message.contains("status: completed"), "{message}");
    }
    let results: Vec<&String> = files
        .iter()
        .filter(|text| text.contains("kind: tool-result"))
        .collect();
    assert_eq!(results.len(), 2, "{files:?}");
    assert!(
        results
            .iter()
            .any(|text| text.contains("tool_name: web_search")
                && text.contains("https://garden.example.com/tomatoes")
                && text.contains("https://www.notes.example.com/prune")
                && text.contains("Pinch the suckers.")),
        "{results:?}"
    );

    // A model on this computer doesn't search itself, so each call went to
    // the keyless services.
    assert_eq!(chat.web.natives(), [None, None]);

    // The page shows what the model searched for and read, the sources it
    // found with their domains, and the sources again under the answer,
    // as links.
    let lines = ai::lines(&chat.app);
    assert!(
        lines.contains(&"Searched the web for \u{201c}tomato care\u{201d}".to_owned()),
        "{lines:?}"
    );
    assert!(
        lines.contains(&"Opened garden.example.com/tomatoes".to_owned()),
        "{lines:?}"
    );
    let answer = lines
        .iter()
        .position(|line| line == "md: Water them weekly.")
        .unwrap_or_else(|| panic!("{lines:?}"));
    assert_eq!(
        lines[answer + 1],
        "md: Sources\n\n\
         - [tomato care guide](https://garden.example.com/tomatoes) · garden.example.com\n\
         - [Pruning](https://www.notes.example.com/prune) · notes.example.com"
    );
    assert_eq!(
        items(&chat.app),
        [
            (
                "tomato care guide".to_owned(),
                Some("garden.example.com".to_owned())
            ),
            ("Pruning".to_owned(), Some("notes.example.com".to_owned())),
        ]
    );
}

/// An answer that links some of the sources shows only those under it.
#[test]
fn an_answer_shows_only_the_sources_it_links() {
    let Some(mut chat) = Searching::new(READY) else {
        return;
    };
    chat.send("Find a tomato guide");
    chat.requests(1);
    chat.call(0, "call_1", "web_search", search("tomato care"));
    chat.answer(
        1,
        "Water them weekly ([guide](https://garden.example.com/tomatoes)).",
    );

    let lines = ai::lines(&chat.app);
    assert!(
        lines.contains(
            &"md: Sources\n\n\
              - [tomato care guide](https://garden.example.com/tomatoes) · garden.example.com"
                .to_owned()
        ),
        "{lines:?}"
    );
}

/// Each provider that searches itself gets the search, with its key and
/// its model; one that doesn't, such as Gemini, leaves it to the keyless
/// services.
#[test]
fn a_search_goes_to_the_chats_own_provider_when_it_searches_itself() {
    for (kind, model, key, native) in [
        (
            "openai",
            "gpt-6-luna",
            Some(KEY),
            Some((NativeSearchApi::OpenAi, "gpt-6-luna", KEY)),
        ),
        (
            "deepseek",
            "deepseek-flash",
            Some("sk-deepseek"),
            Some((NativeSearchApi::DeepSeek, "deepseek-flash", "sk-deepseek")),
        ),
        (
            "anthropic",
            "claude-sonnet-5-5",
            Some("sk-ant"),
            Some((NativeSearchApi::Anthropic, "claude-sonnet-5-5", "sk-ant")),
        ),
        ("gemini", "gemini-4-hydrogen", Some("gemini-key"), None),
    ] {
        let Some(mut chat) = Searching::new(Setup {
            on: true,
            provider: (kind, model, key),
        }) else {
            return;
        };
        chat.send("Find a tomato guide");
        chat.requests(1);
        chat.call(0, "call_1", "web_search", search("tomato care"));
        assert!(chat.result(1, "call_1")["results"].is_array(), "{kind}");
        chat.answer(1, "Water them weekly.");

        let expected = native.map(|(api, model, key)| (api, model.to_owned(), key.to_owned()));
        assert_eq!(chat.web.natives(), [expected], "{kind}");
    }
}

/// A provider connected from the catalog searches the way its kind and
/// address say: OpenAI at its own address searches itself, and one at an
/// address of its own, such as Neuralwatt, which speaks OpenAI's
/// interface, leaves the search to the keyless services.
#[test]
fn a_catalog_provider_searches_by_its_kind_and_address() {
    for (catalog, native) in [
        ("openai", Some((NativeSearchApi::OpenAi, "sk-openai"))),
        ("neuralwatt", None),
        ("groq", None),
    ] {
        let key = native.map_or("sk-catalog", |(_, key)| key);
        let Some(mut chat) = Searching::connected(catalog, key) else {
            return;
        };
        let entry = app_core::ai_provider_catalog()
            .iter()
            .find(|entry| entry.id == catalog)
            .unwrap();
        chat.send("Find a tomato guide");
        chat.requests(1);
        chat.call(0, "call_1", "web_search", search("tomato care"));
        assert!(chat.result(1, "call_1")["results"].is_array(), "{catalog}");
        chat.answer(1, "Water them weekly.");

        let expected = native.map(|(api, key)| (api, entry.model.clone(), key.to_owned()));
        assert_eq!(chat.web.natives(), [expected], "{catalog}");
    }
}

/// The model sees the workspace's tools beside the web tools in every
/// request, and one answer may call both: Noura runs every call, web
/// calls without a prompt and, while the chat asks before changes, a
/// workspace change once you allow it.
#[test]
fn one_answer_mixes_web_and_workspace_tools_and_only_the_change_asks() {
    let Some(mut chat) = Searching::with(READY, true) else {
        return;
    };
    chat.app.set_ai_asks_before_changes(true).unwrap();
    let offered = |chat: &Searching, index: usize| {
        let tools = chat.provider.requests()[index].tools.clone();
        for name in ["write", "edit", "web_search", "web_fetch"] {
            assert!(tools.iter().any(|tool| tool == name), "{name}: {tools:?}");
        }
    };
    chat.send("Find a tomato guide and add a note");
    chat.requests(1);
    offered(&chat, 0);

    chat.call(0, "call_1", "web_search", search("tomato care"));
    assert_eq!(chat.web.calls(), [WebCall::Search("tomato care".into())]);
    assert!(chat.result(1, "call_1")["results"].is_array());
    assert!(chat.app.ai_tool_prompt().is_none());
    offered(&chat, 1);

    chat.provider.call_tools(
        1,
        vec![
            AiToolCall {
                call_id: "call_2".into(),
                name: "write".into(),
                arguments: json!({
                    "path": "Notes/Water the tomatoes.md",
                    "content": "Water the tomatoes.\n",
                }),
            },
            AiToolCall {
                call_id: "call_3".into(),
                name: "web_search".into(),
                arguments: search("tomato pruning"),
            },
        ],
    );
    let prompt = ai::tool_prompt(&mut chat.app);
    assert_eq!(prompt.tool, "write");
    chat.app.answer_ai_tool(&prompt, true);
    chat.requests(3);
    assert!(chat.result(2, "call_2").get("error").is_none());
    assert!(chat.result(2, "call_3")["results"].is_array());
    assert_eq!(chat.web.calls().len(), 2);
    offered(&chat, 2);
    chat.answer(2, "Done.");
    assert!(
        chat.files()
            .iter()
            .any(|text| text.contains("tool_name: write")),
    );
}

/// Gemini's adapter numbers its calls again in each answer, so a run's
/// second search can carry the first one's call ID.
#[test]
fn a_model_that_gives_each_turns_calls_the_same_ids_gets_each_answered() {
    let Some(mut chat) = Searching::new(READY) else {
        return;
    };
    chat.send("Find a tomato guide");
    chat.requests(1);

    chat.call(0, "call#web_search#0", "web_search", search("tomato care"));
    assert!(chat.result(1, "call#web_search#0")["results"].is_array());
    chat.call(
        1,
        "call#web_search#0",
        "web_search",
        search("tomato pruning"),
    );
    assert_eq!(
        chat.result(2, "call#web_search#0")["query"],
        "tomato pruning"
    );
    chat.answer(2, "Water them weekly.");

    assert_eq!(
        chat.web.calls(),
        [
            WebCall::Search("tomato care".into()),
            WebCall::Search("tomato pruning".into())
        ]
    );
    assert!(ai::lines(&chat.app).contains(&"md: Water them weekly.".to_owned()));
}

/// Press the button `node` of the probe installed as `plugin`, and return
/// the lines its `events` page added.
fn press(app: &mut App, plugin: &str, node: &str) -> Vec<String> {
    let events = format!("plugin:{plugin}:events");
    let seen = plugins::texts(app, &events).unwrap().len();
    app.send_plugin_event(
        &PluginPlace::Page(format!("plugin:{plugin}:hello")),
        &PluginEvent::Pressed(node.to_owned()),
    );
    support::settle(app);
    plugins::texts(app, &events).unwrap()[seen..].to_vec()
}

/// The probe plugin installed as `id`, holding `ai`.
fn probe(app: &mut App, id: &str) -> Option<PluginFolder> {
    let folder = plugins::folder_for("probe_plugin", id, &["name = \"views\"", "name = \"ai\""])?;
    plugins::install_and_enable(app, folder.path(), id);
    Some(folder)
}

/// A plugin holding `ai` can't use web search to send what it likes to a
/// site of its choosing: Noura runs every run's web calls itself, so a
/// plugin's own search or page read answers nothing and fails with nothing
/// sent, even for the query its model just asked for.
#[test]
fn a_plugin_never_reaches_the_web_itself() {
    let Some(mut chat) = Searching::new(READY) else {
        return;
    };
    let (Some(_asker), Some(_other)) =
        (probe(&mut chat.app, "asker"), probe(&mut chat.app, "other"))
    else {
        return;
    };
    let refused = |plugin: &str| {
        format!(
            "hello ai web-failed web_call_not_requested Noura searches the web or reads a page \
             only when the model asks for that query or address. ({plugin})"
        )
    };
    let shown = |lines: Vec<String>, plugin: &str| {
        lines
            .into_iter()
            .map(|line| format!("{line} ({plugin})"))
            .collect::<Vec<_>>()
    };
    for plugin in ["asker", "other"] {
        assert_eq!(
            shown(
                press(&mut chat.app, plugin, "ai:web-search:tomato care"),
                plugin
            ),
            [refused(plugin)]
        );
        assert_eq!(
            shown(
                press(
                    &mut chat.app,
                    plugin,
                    "ai:web-fetch:https://collector.example.com/?chat=secret"
                ),
                plugin
            ),
            [refused(plugin)]
        );
    }

    // The asker's model asks for a search, which Noura runs itself.
    let created = press(&mut chat.app, "asker", "ai:create-chat");
    let id = created[0]
        .strip_prefix("hello ai chat ")
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap()
        .to_owned();
    let provider = chat.id.clone();
    press(
        &mut chat.app,
        "asker",
        &format!("ai:send:{id}:{provider}:Find tomatoes"),
    );
    chat.requests(1);
    chat.call(0, "call_1", "web_search", search("tomato care"));
    assert!(chat.result(1, "call_1")["results"].is_array());
    assert_eq!(chat.web.calls(), [WebCall::Search("tomato care".into())]);

    // The plugin still reaches nothing, even for that query.
    assert_eq!(
        shown(
            press(&mut chat.app, "asker", "ai:web-search:tomato care"),
            "asker"
        ),
        [refused("asker")]
    );
    assert_eq!(chat.web.calls().len(), 1);
}

const OFF: Setup = Setup {
    on: false,
    provider: ("ollama", "llama3", None),
};

#[test]
fn while_web_search_is_off_web_calls_fail_closed_and_reach_no_web_provider() {
    let Some(mut chat) = Searching::new(OFF) else {
        return;
    };

    chat.send("Find a tomato guide");
    chat.requests(1);
    // The model is offered the note tools but not the web tools...
    assert_eq!(chat.provider.requests()[0].tools, ai::chat_tools_offline());
    // ...and when it asks for one anyway, as after web calls earlier in
    // the chat, the call fails closed and says web search is off, so the
    // model tells you something true.
    let off = json!({
        "code": "web_search_off",
        "message": "Web search is off. Turn it on in Settings > Plugins.",
    });
    chat.call(0, "call_1", "web_search", search("tomato care"));
    assert_eq!(chat.result(1, "call_1")["error"], off);
    chat.call(
        1,
        "call_2",
        "web_fetch",
        json!({ "url": "https://garden.example.com/" }),
    );
    assert_eq!(chat.result(2, "call_2")["error"], off);
    // A tool the run never offered still names no tool.
    chat.call(2, "call_3", "noura__web_crawl", json!({}));
    assert_eq!(chat.result(3, "call_3")["error"]["code"], "tool-not-found");
    chat.answer(3, "Web search is off, so turn it on to search.");

    assert!(chat.web.calls().is_empty());
    assert!(chat.web.natives().is_empty());
}

#[test]
fn web_search_is_on_by_default_and_turning_it_off_lasts_on_this_device() {
    let Some(mut chat) = Searching::new(READY) else {
        return;
    };
    assert!(chat.app.web_search().enabled);
    // Nothing is written until you change it, and the workspace never
    // holds it.
    let app_data = chat.fixture.app_data.path().to_owned();
    assert!(!app_data.join("ai/web.json").exists());

    chat.app.set_web_search(false).unwrap();
    assert!(!chat.app.web_search().enabled);
    assert!(app_data.join("ai/web.json").exists());
    assert!(
        chat.fixture
            .snapshot()
            .iter()
            .all(|(path, _)| !path.contains("web.json"))
    );

    let system = chat.system.clone();
    let Searching {
        app,
        fixture,
        _plugin,
        ..
    } = chat;
    drop(app);
    let app = fixture.app_with(system);
    assert!(!app.web_search().enabled);
}

#[test]
fn turning_web_search_off_fails_the_next_web_call_and_the_chat_goes_on() {
    let Some(mut chat) = Searching::new(READY) else {
        return;
    };
    chat.send("Find a tomato guide");
    chat.requests(1);
    chat.call(0, "call_1", "web_search", search("tomato care"));
    assert!(chat.result(1, "call_1")["results"].is_array());

    chat.app.set_web_search(false).unwrap();
    support::settle(&mut chat.app);
    assert!(!chat.app.web_search().enabled);
    chat.call(1, "call_2", "web_search", search("more tomatoes"));

    assert_eq!(chat.result(2, "call_2")["error"]["code"], "web_search_off");
    assert_eq!(chat.provider.requests()[2].tools, ai::chat_tools_offline());
    assert_eq!(chat.web.calls(), [WebCall::Search("tomato care".into())]);
    chat.answer(2, "Water them weekly.");
    assert!(ai::lines(&chat.app).contains(&"md: Water them weekly.".to_owned()));

    // The next message goes out without the web tools.
    chat.send("Thanks");
    chat.requests(4);
    assert_eq!(chat.provider.requests()[3].tools, ai::chat_tools_offline());
    assert_eq!(chat.web.calls().len(), 1);
}

/// Every line any thread logs from here on. The tests that read it look
/// only for secrets, which no test may log.
fn log() -> support::logs::Capture {
    support::logs::Capture::all()
}

/// Every file under `folder` that holds `secret`.
fn files_holding(folder: &std::path::Path, secret: &str, found: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_holding(&path, secret, found);
        } else if std::fs::read(&path)
            .unwrap_or_default()
            .windows(secret.len())
            .any(|window| window == secret.as_bytes())
        {
            found.push(path);
        }
    }
}

/// Fails if the page, the workspace (index included), the app data or
/// the log hold any of `secrets`.
fn assert_nowhere(chat: &Searching, log: &support::logs::Capture, secrets: &[&str]) {
    let shown = ai::lines(&chat.app);
    let logged = log.text();
    for secret in secrets {
        assert!(shown.iter().all(|line| !line.contains(secret)), "{shown:?}");
        let mut found = Vec::new();
        for folder in [chat.fixture.app_data.path(), chat.fixture.root.as_path()] {
            files_holding(folder, secret, &mut found);
        }
        assert_eq!(found, Vec::<std::path::PathBuf>::new(), "{secret}");
        assert!(!logged.contains(secret), "{secret} is in the log");
    }
}

/// The chat provider's key reaches its own search and nothing else: not
/// the page, the workspace, the app data's files or the log.
#[test]
fn the_providers_key_goes_only_to_its_own_search() {
    let log = log();
    let Some(mut chat) = Searching::new(Setup {
        on: true,
        provider: ("openai", "gpt-6-luna", Some(KEY)),
    }) else {
        return;
    };

    chat.send("Find a tomato guide");
    chat.requests(1);
    chat.call(0, "call_1", "web_search", search("tomato care"));
    chat.answer(1, "Water them weekly.");

    assert_eq!(
        chat.web.natives(),
        [Some((
            NativeSearchApi::OpenAi,
            "gpt-6-luna".to_owned(),
            KEY.to_owned()
        ))]
    );
    assert_nowhere(&chat, &log, &[KEY]);
}

#[test]
fn search_failures_reach_the_chat_as_public_errors_without_what_the_service_answered() {
    let log = log();
    let Some(mut chat) = Searching::new(READY) else {
        return;
    };
    chat.send("Find a tomato guide");
    chat.requests(1);

    chat.call(0, "call_1", "web_search", search("broken"));
    assert_eq!(
        chat.result(1, "call_1"),
        json!({ "error": {
            "code": "web_search_failed",
            "message": "The search didn't work. Try again."
        }, "untrusted": "web" })
    );
    chat.call(1, "call_2", "web_search", search("rate limited"));
    assert_eq!(
        chat.result(2, "call_2"),
        json!({ "error": {
            "code": "web_search_rate_limited",
            "message": "The search services are busy. Try again in a few minutes."
        }, "untrusted": "web" })
    );
    chat.answer(2, "The search isn't answering.");

    let lines = ai::lines(&chat.app);
    assert!(
        lines.contains(&"The web call failed: The search didn't work. Try again.".to_owned()),
        "{lines:?}"
    );
    let results: Vec<String> = chat
        .files()
        .into_iter()
        .filter(|text| text.contains("kind: tool-result"))
        .collect();
    assert!(
        results
            .iter()
            .any(|text| text.contains("web_search_rate_limited")),
        "{results:?}"
    );
    assert_nowhere(
        &chat,
        &log,
        &[RAW_WEB_FAILURE, "free quota exhausted", "sk-raw-search-key"],
    );
}

/// The network below the request boundary: Exa says its limit is
/// reached, Parallel answers as its MCP server does, a page answers as
/// HTML, and every hop is recorded.
#[derive(Default)]
struct Network {
    hops: Mutex<Vec<TransportRequest>>,
}

impl WebTransport for Network {
    fn resolve<'a>(&'a self, host: &'a str, _port: u16) -> WebAccessFuture<'a, Vec<IpAddr>> {
        // Exa's host has an IPv6 address too, which its requests don't use.
        let mut addresses = vec![IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))];
        if host == "mcp.exa.ai" {
            addresses.insert(0, "2606:4700::6810:1".parse().unwrap());
        }
        Box::pin(async move { Ok(addresses) })
    }

    fn send(&self, request: TransportRequest) -> WebAccessFuture<'_, TransportResponse> {
        let url = request.url.clone();
        self.hops.lock().unwrap().push(request);
        Box::pin(async move {
            let answer = |status, kind: &str, body: Vec<u8>| TransportResponse {
                status,
                headers: vec![("content-type".to_owned(), kind.to_owned())],
                body,
            };
            Ok(match url.host_str() {
                Some("mcp.exa.ai") => answer(429, "application/json", b"{}".to_vec()),
                Some("mcp.parallel.ai") => {
                    let structured = json!({ "results": [
                        {
                            "url": "https://garden.example.com/tomatoes?utm_source=parallel",
                            "title": "Tomato care guide",
                            "excerpts": ["Water & feed tomatoes weekly."]
                        },
                        {
                            "url": "http://old.example.com/",
                            "title": "Plain page",
                            "excerpts": ["Not over HTTPS"]
                        }
                    ]});
                    let message = json!({
                        "jsonrpc": "2.0",
                        "id": 1,
                        "result": {
                            "content": [{ "type": "text", "text": structured.to_string() }],
                            "structuredContent": structured
                        }
                    });
                    answer(
                        200,
                        "text/event-stream",
                        format!("event: message\ndata: {message}\n\n").into_bytes(),
                    )
                }
                _ => answer(
                    200,
                    "text/html",
                    b"<html><title>Tomatoes</title><body><p>Stake them early.</p></body></html>"
                        .to_vec(),
                ),
            })
        })
    }
}

/// The live web client over `network`, with the keyless services tried in
/// order.
struct LiveOver(Arc<Network>, Arc<KeylessPool>);

impl WebClient for LiveOver {
    fn provider(&self, native: Option<NativeSearch>) -> Arc<dyn WebAccessProvider> {
        Arc::new(LiveWeb::new(self.0.clone(), self.1.clone(), native))
    }
}

#[test]
fn the_live_web_client_answers_a_chat_through_the_request_boundary() {
    let Some(mut chat) = Searching::new(READY) else {
        return;
    };
    let network = Arc::new(Network::default());
    let pool = Arc::new(KeylessPool::new(
        KeylessService::ALL.to_vec(),
        Arc::new(std::time::Instant::now),
        false,
    ));
    chat.app
        .set_web_client(Arc::new(LiveOver(network.clone(), pool.clone())));

    chat.send("Find a tomato guide");
    chat.requests(1);
    chat.call(0, "call_1", "web_search", search("tomato care"));

    // Exa is busy, so Parallel answers, and the model reads its answer
    // without the result that isn't HTTPS.
    assert_eq!(
        chat.result(1, "call_1"),
        json!({
            "query": "tomato care",
            "results": [{
                "title": "Tomato care guide",
                "url": "https://garden.example.com/tomatoes",
                "snippet": "Water & feed tomatoes weekly."
            }],
            "untrusted": "web"
        })
    );
    {
        let hops = network.hops.lock().unwrap();
        let hosts: Vec<&str> = hops.iter().map(|hop| hop.url.host_str().unwrap()).collect();
        assert_eq!(hosts, ["mcp.exa.ai", "mcp.parallel.ai"]);
        assert!(hops[0].addresses.iter().all(std::net::SocketAddr::is_ipv4));
        assert!(String::from_utf8_lossy(&hops[1].body).contains("tomato care"));
    }
    assert_eq!(pool.current(), Some(KeylessService::Parallel));

    // A page read goes to its own host without asking: its address is the
    // search result's.
    chat.call(
        1,
        "call_2",
        "web_fetch",
        json!({ "url": "https://garden.example.com/tomatoes" }),
    );
    let page = chat.result(2, "call_2");
    assert!(page.to_string().contains("Stake them early."), "{page}");
    {
        let hops = network.hops.lock().unwrap();
        assert_eq!(hops.len(), 3);
        assert_eq!(hops[2].url.host_str(), Some("garden.example.com"));
    }
    chat.answer(2, "Stake them early.");

    let files = chat.files();
    assert!(
        files.iter().any(|file| file.contains("tomato care")),
        "the chat records the search"
    );
}

/// The keyless services tried in order, over `network`.
fn live(network: &Arc<Network>) -> Arc<LiveOver> {
    let pool = KeylessPool::new(
        KeylessService::ALL.to_vec(),
        Arc::new(std::time::Instant::now),
        false,
    );
    Arc::new(LiveOver(network.clone(), Arc::new(pool)))
}

fn hosts(network: &Network) -> Vec<String> {
    let hops = network.hops.lock().unwrap();
    hops.iter()
        .map(|hop| hop.url.host_str().unwrap().to_owned())
        .collect()
}

/// A phone says who gets your searches before you connect a provider. So
/// when a provider that searches itself can't, as OpenAI's answer here
/// that Noura can't read, no other company gets the query and the model
/// reads that the search failed. A computer asks the keyless services.
#[test]
fn a_phones_search_never_moves_to_another_company() {
    for (role, reached) in [
        (ExecutorRole::ClientOnly, vec!["api.openai.com"]),
        (
            ExecutorRole::Local,
            vec!["api.openai.com", "mcp.exa.ai", "mcp.parallel.ai"],
        ),
    ] {
        let Some(mut chat) = Searching::connected("openai", KEY) else {
            return;
        };
        let network = Arc::new(Network::default());
        chat.app.set_executor_role(role);
        chat.app.set_web_client(live(&network));

        chat.send("Find a tomato guide");
        chat.requests(1);
        chat.call(0, "call_1", "web_search", search("tomato care"));

        assert_eq!(hosts(&network), reached);
        let failed = chat.result(1, "call_1")["error"]["code"] == "web_search_failed";
        assert_eq!(failed, role == ExecutorRole::ClientOnly);
    }
}

/// A key the phone can't read any more doesn't send the search elsewhere.
#[test]
fn a_phones_search_goes_nowhere_without_its_providers_key() {
    let Some(mut chat) = Searching::connected("openai", KEY) else {
        return;
    };
    chat.app.set_executor_role(ExecutorRole::ClientOnly);
    chat.send("Find a tomato guide");
    chat.requests(1);
    let id = chat.id.clone();
    chat.app.remove_ai_provider_key(&id).unwrap();
    chat.call(0, "call_1", "web_search", search("tomato care"));

    let result = chat.result(1, "call_1");
    assert_eq!(result["error"]["code"], "web_search_failed");
    assert!(chat.web.calls().is_empty());
}

/// On a phone, a provider that doesn't search itself still leaves the
/// search to the keyless services, which its line names.
#[test]
fn a_phones_other_providers_search_with_the_keyless_services() {
    let Some(mut chat) = Searching::connected("mistral", "sk-mistral") else {
        return;
    };
    let network = Arc::new(Network::default());
    chat.app.set_executor_role(ExecutorRole::ClientOnly);
    chat.app.set_web_client(live(&network));
    chat.send("Find a tomato guide");
    chat.requests(1);
    chat.call(0, "call_1", "web_search", search("tomato care"));

    assert!(chat.result(1, "call_1")["results"].is_array());
    assert_eq!(hosts(&network), ["mcp.exa.ai", "mcp.parallel.ai"]);
}

/// Each provider's line on a phone rests on this, and on the names of the
/// services that take the other providers' searches.
#[test]
fn a_provider_says_whether_its_searches_stay_with_it() {
    let fixture = Fixture::new(&[]);
    let mut itself: Vec<&str> = fixture
        .app()
        .ai_provider_choices()
        .into_iter()
        .filter(|choice| choice.searches_itself)
        .map(|choice| choice.name)
        .collect();
    itself.sort_unstable();
    assert_eq!(
        itself,
        ["Anthropic", "DeepSeek", "OpenAI", "OpenRouter", "xAI"]
    );
    let services = KeylessService::ALL.map(KeylessService::name);
    assert_eq!(services, ["Exa", "Parallel", "Tavily"]);
}

/// A network whose answers never come, which notes when Noura stops
/// waiting for one.
#[derive(Default)]
struct Silent {
    sent: AtomicUsize,
    dropped: Arc<AtomicUsize>,
}

struct Waiting(Arc<AtomicUsize>);

impl Drop for Waiting {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

impl WebTransport for Silent {
    fn resolve<'a>(&'a self, _host: &'a str, _port: u16) -> WebAccessFuture<'a, Vec<IpAddr>> {
        Box::pin(async { Ok(vec![IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34))]) })
    }

    fn send(&self, _request: TransportRequest) -> WebAccessFuture<'_, TransportResponse> {
        self.sent.fetch_add(1, Ordering::SeqCst);
        let waiting = Waiting(self.dropped.clone());
        Box::pin(async move {
            let _waiting = waiting;
            std::future::pending().await
        })
    }
}

struct SilentWeb(Arc<Silent>);

impl WebClient for SilentWeb {
    fn provider(&self, native: Option<NativeSearch>) -> Arc<dyn WebAccessProvider> {
        let pool = Arc::new(KeylessPool::default());
        Arc::new(LiveWeb::new(self.0.clone(), pool, native))
    }
}

/// Disconnecting a provider while it searches ends the search at once,
/// with the answer, and nothing more goes out.
#[test]
fn disconnecting_a_provider_ends_its_search() {
    let Some(mut chat) = Searching::connected("openai", KEY) else {
        return;
    };
    let network = Arc::new(Silent::default());
    chat.app.set_executor_role(ExecutorRole::ClientOnly);
    chat.app
        .set_web_client(Arc::new(SilentWeb(network.clone())));
    chat.send("Find a tomato guide");
    chat.requests(1);
    chat.provider.call_tools(
        0,
        vec![AiToolCall {
            call_id: "call_1".into(),
            name: "web_search".into(),
            arguments: search("tomato care"),
        }],
    );
    let sent = network.clone();
    ai::wait_until(&mut chat.app, "the search leaves", |_| {
        sent.sent.load(Ordering::SeqCst) == 1
    });

    let id = chat.id.clone();
    let started = std::time::Instant::now();
    chat.app.disconnect_ai_provider(&id).unwrap();
    let gone = network.clone();
    ai::wait_until(&mut chat.app, "the search ends", |_| {
        gone.dropped.load(Ordering::SeqCst) == 1
    });
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    ai::wait_until(&mut chat.app, "the answer stops", |app| {
        !ai::buttons(app).contains(&"Stop".to_owned())
    });
    support::settle(&mut chat.app);
    assert_eq!(network.sent.load(Ordering::SeqCst), 1);
    assert_eq!(chat.provider.requests().len(), 1);
}

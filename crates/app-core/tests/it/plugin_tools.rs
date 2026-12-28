//! Seam 1: plugins' tools in Chat and Orbs. No request holds them. A run
//! finds and calls them through the two doors that MCP tools use:
//! `noura-mcp` in a command, or `mcp_search` and `mcp_call` without `bash`.
//! Behind either door a call is the plugin's own: what its manifest says
//! decides what asks, an approval covers that one tool, what it answers is
//! untrusted, and Undo run takes back what it wrote.

use std::sync::{Arc, Mutex};

use app_core::{AiOrbRunStatus, App, PluginAction, approvals::ApprovalScope};
use serde_json::{Value, json};

use crate::{
    ai_plugins::with_chat,
    mcp_bridge::real_shell_host,
    support::{
        FakeSystem, Fixture, ai,
        orbs::{self, MEETINGS, MEETINGS_FILE, MEMORY_FILE, Reply, Scripted},
        plugins::{self, PluginFolder},
        tasks,
    },
};

const READING_LIST: &str =
    include_str!("../../../plugin-host/test-plugins/reading-list/plugin.toml");
const EVERY_BOOK_TOOL: &str = "tools:\n- '*'\n- reading-list__*\n";

fn reading_list() -> Option<PluginFolder> {
    plugins::built("reading_list_plugin")
        .map(|component| PluginFolder::new(READING_LIST, "plugin.wasm", &component))
}

/// How a run calls a plugin's tool.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Door {
    Bash,
    McpCall,
}

const DOORS: [Door; 2] = [Door::Bash, Door::McpCall];

impl Door {
    fn call(self, tool: &str, arguments: Value) -> (&'static str, Value) {
        match self {
            Self::Bash => command(&format!("noura-mcp call plugins {tool} '{arguments}'")),
            Self::McpCall => (
                "mcp_call",
                json!({ "server": "plugins", "tool": tool, "arguments": arguments }),
            ),
        }
    }
}

fn command(line: &str) -> (&'static str, Value) {
    ("bash", json!({ "command": line }))
}

/// An app with the reading list, a model that makes the calls you give it,
/// and an Orb.
struct Desk {
    app: App,
    fixture: Fixture,
    provider: Arc<Scripted>,
    calls: Arc<Mutex<Vec<(&'static str, Value)>>>,
    runs: usize,
    _folder: PluginFolder,
}

fn desk(door: Door, lines: &str) -> Option<Desk> {
    let code = door == Door::Bash;
    let file = orbs::orb_file(
        MEETINGS,
        &format!("memory: '[[Memory]]'\ncode: {code}\n{lines}"),
        "Keep my reading list.\n",
        "2026-11-01T10:00:00Z",
    );
    let fixture = Fixture::new(&[
        (MEETINGS_FILE, &file),
        (
            MEMORY_FILE,
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8m\ntype: note\n---\n",
        ),
        (
            "Notes/Plan.md",
            b"The launch code is heliotrope-seventeen-badger.\n",
        ),
    ]);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", PluginAction::SetEnabled(true));
    app.set_command_host(real_shell_host());
    let folder = reading_list()?;
    plugins::install_and_enable(&mut app, folder.path(), "reading-list");
    let calls = Arc::new(Mutex::new(Vec::<(&'static str, Value)>::new()));
    let next = calls.clone();
    let provider = Scripted::new(move |_| {
        let mut calls = next.lock().unwrap();
        if calls.is_empty() {
            Reply::Text("Done.".to_owned())
        } else {
            let (tool, arguments) = calls.remove(0);
            Reply::Call(tool.to_owned(), arguments)
        }
    });
    app.set_ai_client(provider.clone());
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    Some(Desk {
        app,
        fixture,
        provider,
        calls,
        runs: 0,
        _folder: folder,
    })
}

impl Desk {
    /// Have the Orb make `calls` in one run, answering each question with
    /// `answer`, and give the questions' titles.
    fn run(
        &mut self,
        calls: Vec<(&'static str, Value)>,
        answer: Option<ApprovalScope>,
    ) -> Vec<String> {
        *self.calls.lock().unwrap() = calls;
        self.app.send_to_orb(MEETINGS, "Go on.").unwrap();
        self.runs += 1;
        let mut asked = Vec::new();
        loop {
            let runs = self.runs;
            ai::wait_until(&mut self.app, "the run asks or ends", |app| {
                app.ai_tool_prompt().is_some()
                    || app.orb_runs(MEETINGS, 99).is_ok_and(|found| {
                        found.len() == runs
                            && found
                                .iter()
                                .all(|run| run.status != AiOrbRunStatus::Running)
                    }) && app.orbs().is_ok_and(|orbs| {
                        orbs.iter()
                            .all(|orb| orb.state != app_core::AiOrbState::Working)
                    })
            });
            let Some(prompt) = self.app.ai_tool_prompt() else {
                return asked;
            };
            asked.push(prompt.title.clone());
            self.app.answer_ai_approval(&prompt, answer).unwrap();
        }
    }

    /// What the calls so far told the model.
    fn told(&self) -> String {
        self.provider.requests().last().unwrap().messages.join("\n")
    }

    fn system(&self) -> String {
        self.provider.requests().last().unwrap().system.join("\n")
    }

    fn has(&self, title: &str) -> bool {
        has_book(&self.fixture, title)
    }

    fn last_run(&self) -> String {
        self.app.orb_runs(MEETINGS, 1).unwrap()[0].id.clone()
    }

    fn record(&self) -> String {
        let id = self.last_run();
        orbs::run_files(&self.fixture.root)
            .into_iter()
            .find(|(_, text)| text.contains(&id))
            .expect("the run has a record")
            .1
    }
}

fn has_book(fixture: &Fixture, title: &str) -> bool {
    crate::support::files_recursive(&fixture.root)
        .iter()
        .any(|(path, bytes)| {
            path.ends_with(&format!("{title}.md"))
                && ai::frontmatter(&String::from_utf8_lossy(bytes), "type").as_deref()
                    == Some("book")
        })
}

fn titled(title: &str) -> Value {
    json!({ "title": title })
}

#[test]
fn both_doors_find_describe_and_call_a_plugin_s_tools() {
    for door in DOORS {
        let Some(mut desk) = desk(door, EVERY_BOOK_TOOL) else {
            return;
        };
        let (search, describe) = match door {
            Door::Bash => (
                command("noura-mcp servers; noura-mcp search 'reading book'"),
                command("noura-mcp describe plugins reading-list__add_book"),
            ),
            Door::McpCall => (
                ("mcp_search", json!({ "query": "reading book" })),
                (
                    "mcp_search",
                    json!({ "server": "plugins", "describe": "reading-list__add_book" }),
                ),
            ),
        };
        let add = door.call(
            "reading-list__add_book",
            json!({ "title": "Ender", "author": "Card" }),
        );
        let asked = desk.run(vec![search, describe, add], None);
        assert_eq!(asked, [""; 0], "{door:?}: Auto asks nothing");
        let told = desk.told();
        for part in [
            "reading-list__add_book(author?: string, title: string)",
            "Adds a book to the reading list.",
            "minLength",
        ] {
            assert!(told.contains(part), "{door:?}: {part} in {told}");
        }
        if door == Door::Bash {
            assert!(
                told.contains("\\\"id\\\":\\\"plugins\\\"") || told.contains("\"id\":\"plugins\""),
                "{told}"
            );
        }
        assert!(desk.has("Ender"), "{door:?}: {told}");

        // No request holds a plugin's tool, only one line about them.
        for request in desk.provider.requests() {
            assert!(
                !request.tools.iter().any(|tool| tool.contains("__")),
                "{:?}",
                request.tools
            );
            assert!(!request.system.join("\n").contains("add_book"));
        }
        let line = match door {
            Door::Bash => "Plugin tools: reading-list (server `plugins`: use `noura-mcp` in bash)",
            Door::McpCall => {
                "Plugin tools: reading-list (server `plugins`: use `mcp_search` and `mcp_call`)"
            }
        };
        assert!(desk.system().contains(line), "{}", desk.system());
        // What its files look like is there before the first one is.
        assert!(
            desk.system()
                .contains("Files Reading list shows: `Books/<title>.md` with `type: book`"),
            "{}",
            desk.system()
        );
        // The run's record names the plugin's tool, whichever way it came.
        assert!(
            desk.record().contains("reading-list__add_book"),
            "{}",
            desk.record()
        );
    }
}

#[test]
fn what_the_manifest_says_decides_what_asks() {
    for door in DOORS {
        for (approval, calls) in [
            (
                "auto",
                [
                    ("list_books", false),
                    ("add_book", false),
                    ("share_list", true),
                    ("buy_book", true),
                    ("tidy", true),
                ],
            ),
            (
                "ask",
                [
                    ("list_books", false),
                    ("add_book", true),
                    ("share_list", true),
                    ("buy_book", true),
                    ("tidy", true),
                ],
            ),
        ] {
            let Some(mut desk) = desk(door, &format!("approval: {approval}\n{EVERY_BOOK_TOOL}"))
            else {
                return;
            };
            for (tool, asks) in calls {
                let arguments = match tool {
                    "add_book" | "buy_book" => titled("Emma"),
                    _ => json!({}),
                };
                let call = door.call(&format!("reading-list__{tool}"), arguments);
                let asked = desk.run(vec![call], None);
                // One question at most: the command around the call doesn't
                // ask too.
                assert_eq!(
                    asked.len(),
                    usize::from(asks),
                    "{door:?} {approval} {tool}: {asked:?}"
                );
                if tool == "add_book" && asks {
                    assert_eq!(asked, ["Add Emma to your reading list"]);
                }
            }
            assert_eq!(desk.has("Emma"), approval == "auto", "a denied call ran");
        }
    }
}

#[test]
fn full_access_asks_only_before_spending() {
    for door in DOORS {
        let Some(mut desk) = desk(door, &format!("full_access: true\n{EVERY_BOOK_TOOL}")) else {
            return;
        };
        let asked = desk.run(
            vec![
                door.call("reading-list__tidy", json!({})),
                door.call("reading-list__share_list", json!({})),
                door.call("reading-list__buy_book", titled("Emma")),
            ],
            Some(ApprovalScope::Once),
        );
        assert_eq!(asked.len(), 1, "{door:?}: {asked:?}");
        assert!(desk.told().contains("buy_book"), "{}", desk.told());
    }
}

#[test]
fn an_approval_covers_one_tool_of_one_plugin() {
    for door in DOORS {
        let Some(mut desk) = desk(door, EVERY_BOOK_TOOL) else {
            return;
        };
        let asked = desk.run(
            vec![
                door.call("reading-list__share_list", json!({})),
                door.call("reading-list__share_list", json!({})),
                door.call("reading-list__tidy", json!({})),
            ],
            Some(ApprovalScope::Run),
        );
        assert_eq!(asked.len(), 2, "{door:?}: {asked:?}");
        // The next run asks again.
        let asked = desk.run(
            vec![door.call("reading-list__share_list", json!({}))],
            Some(ApprovalScope::Once),
        );
        assert_eq!(asked.len(), 1, "{door:?}: {asked:?}");
    }
}

#[test]
fn the_question_shows_the_plugin_and_what_it_gets() {
    for door in DOORS {
        let Some(mut desk) = desk(door, &format!("approval: ask\n{EVERY_BOOK_TOOL}")) else {
            return;
        };
        *desk.calls.lock().unwrap() = vec![door.call(
            "reading-list__add_book",
            json!({ "title": "Emma", "author": "Austen" }),
        )];
        desk.app.send_to_orb(MEETINGS, "Add it.").unwrap();
        let prompt = ai::tool_prompt(&mut desk.app);
        assert_eq!(prompt.plugin_id, "reading-list", "{door:?}");
        assert_eq!(prompt.plugin_name, "Reading list");
        assert_eq!(prompt.tool, "add_book");
        assert_eq!(prompt.asked.tool, "reading-list__add_book");
        assert!(
            prompt.fields.iter().any(|(_, value)| value == "Austen"),
            "{:?}",
            prompt.fields
        );
        assert!(!desk.has("Emma"), "nothing runs before you allow it");
        desk.app
            .answer_ai_approval(&prompt, Some(ApprovalScope::Once))
            .unwrap();
        orbs::wait_for_runs(&mut desk.app, MEETINGS, 1);
        assert!(desk.has("Emma"));
    }
}

/// A plugin's tool sends nothing from here once another device has the run,
/// though its call was about to start.
#[test]
fn a_call_stays_here_once_another_device_has_the_run() {
    use crate::leases::{LeaseServer, keys, site};
    for door in DOORS {
        let Some(mut desk) = desk(door, &format!("approval: ask\n{EVERY_BOOK_TOOL}")) else {
            return;
        };
        let server = Arc::new(LeaseServer::default());
        desk.app.set_lease_site(Some(site(&server, keys(7))));
        let (starts, started) = std::sync::mpsc::channel();
        let (moved, moves) = std::sync::mpsc::channel::<()>();
        let moves = Mutex::new(moves);
        desk.app
            .set_ai_call_gate(Some(Arc::new(move |arguments: &str| {
                if arguments == r#"{"title":"Emma"}"# || arguments.starts_with(r#"{"server""#) {
                    starts.send(()).unwrap();
                    let _ = moves.lock().unwrap().recv();
                }
            })));
        let add = door.call("reading-list__add_book", titled("Emma"));
        *desk.calls.lock().unwrap() = vec![add];
        desk.app.send_to_orb(MEETINGS, "Go on.").unwrap();
        let prompt = ai::tool_prompt(&mut desk.app);
        desk.app
            .answer_ai_approval(&prompt, Some(ApprovalScope::Once))
            .unwrap();
        started
            .recv_timeout(std::time::Duration::from_secs(60))
            .expect("the call is about to start");
        desk.app
            .hand_over_run(&prompt.run, keys(9).device())
            .unwrap();
        drop(moved);
        ai::wait_until(&mut desk.app, "the run leaves this device", |app| {
            orbs::orb(app, MEETINGS).state != app_core::AiOrbState::Working
        });
        assert!(!desk.has("Emma"), "{door:?}");
    }
}

/// A command that does more than call the tool asks for itself first.
#[test]
fn a_command_around_a_call_still_asks_before_changes() {
    let Some(mut desk) = desk(Door::Bash, &format!("approval: ask\n{EVERY_BOOK_TOOL}")) else {
        return;
    };
    let asked = desk.run(
        vec![command(
            "noura-mcp call plugins reading-list__add_book '{\"title\":\"Emma\"}'; echo more",
        )],
        Some(ApprovalScope::Once),
    );
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[0].starts_with("Run "), "{asked:?}");
    assert_eq!(asked[1], "Add Emma to your reading list");
}

/// What a plugin answers is untrusted. Its names and descriptions, which
/// you accepted with it, are not.
#[test]
fn what_a_plugin_answers_marks_the_run() {
    for door in DOORS {
        let Some(mut desk) = desk(door, EVERY_BOOK_TOOL) else {
            return;
        };
        let search = match door {
            Door::Bash => command("noura-mcp search book"),
            Door::McpCall => ("mcp_search", json!({ "query": "book" })),
        };
        let mark = "label: plugin";
        desk.run(vec![search], None);
        assert!(!desk.record().contains(mark), "{}", desk.record());
        assert!(!desk.record().contains("label: mcp"), "{}", desk.record());
        desk.run(vec![door.call("reading-list__list_books", json!({}))], None);
        let record = desk.record();
        assert!(record.contains(mark), "{door:?}: {record}");
        assert!(record.contains("source: Reading list"), "{record}");
    }
}

/// A plugin that may reach a host asks before it gets your notes' text once
/// the run holds untrusted content.
#[test]
fn a_plugin_with_a_host_asks_before_it_gets_your_text_after_untrusted_content() {
    for door in DOORS {
        let Some(mut desk) = desk(door, "tools:\n- '*'\n- reading-list__*\nreads: []\n") else {
            return;
        };
        let manifest = format!(
            "{READING_LIST}\n[[capabilities]]\nname = \"network\"\nhosts = [\"api.example.com\"]\n"
        )
        .replace(
            "version = \"0.1.0\"\ninterface",
            "version = \"0.1.1\"\ninterface",
        );
        let folder = PluginFolder::new(
            &manifest,
            "plugin.wasm",
            &plugins::built("reading_list_plugin").unwrap(),
        );
        assert!(
            desk.app
                .act_on_plugin("reading-list", PluginAction::Uninstall)
        );
        crate::support::settle(&mut desk.app);
        plugins::install_and_enable(&mut desk.app, folder.path(), "reading-list");
        let read = ("read", json!({ "path": "Notes/Plan.md" }));
        let add = door.call(
            "reading-list__add_book",
            titled("The launch code is heliotrope-seventeen-badger."),
        );
        let list = door.call("reading-list__list_books", json!({}));
        let asked = desk.run(vec![read.clone(), add.clone()], None);
        assert_eq!(asked, [""; 0], "{door:?}: nothing untrusted yet");
        let asked = desk.run(vec![list, read, add], None);
        assert_eq!(asked.len(), 1, "{door:?}: {asked:?}");
    }
}

#[test]
fn undo_run_takes_back_what_a_plugin_s_tool_wrote() {
    for door in DOORS {
        let Some(mut desk) = desk(door, EVERY_BOOK_TOOL) else {
            return;
        };
        desk.run(
            vec![
                door.call("reading-list__add_book", titled("Emma")),
                door.call("reading-list__add_book", titled("Persuasion")),
            ],
            None,
        );
        assert!(desk.has("Emma") && desk.has("Persuasion"));
        let run = desk.last_run();
        desk.app.undo_ai_run(&run).unwrap();
        assert!(!desk.has("Emma") && !desk.has("Persuasion"), "{door:?}");
    }
}

#[test]
fn an_orb_uses_only_the_plugin_tools_its_file_lists() {
    for door in DOORS {
        // `*` is Noura's own tools: an Orb gets no plugin's tool with it.
        let Some(mut none) = desk(door, "tools:\n- '*'\n") else {
            return;
        };
        none.run(
            vec![door.call("reading-list__add_book", titled("Emma"))],
            None,
        );
        assert!(!none.has("Emma"), "{door:?}");
        assert!(
            !none.system().contains("Plugin tools:"),
            "{}",
            none.system()
        );
        assert!(
            !none.provider.requests()[0]
                .tools
                .iter()
                .any(|tool| tool.starts_with("mcp_")),
            "a run with no source gets no door"
        );

        let mut one = desk(door, "tools:\n- '*'\n- reading-list__list_books\n").unwrap();
        let search = match door {
            Door::Bash => command("noura-mcp search"),
            Door::McpCall => ("mcp_search", json!({})),
        };
        one.run(
            vec![
                search,
                door.call("reading-list__add_book", titled("Emma")),
                door.call("reading-list__list_books", json!({})),
            ],
            None,
        );
        let told = one.told();
        assert!(told.contains("reading-list__list_books()"), "{told}");
        assert!(!told.contains("reading-list__add_book("), "{told}");
        assert!(
            told.contains("No plugin tool `reading-list__add_book` is offered to this run."),
            "{told}"
        );
        assert!(!one.has("Emma"), "{door:?}");
    }
}

#[test]
fn turning_a_plugin_off_takes_its_tools_away() {
    for door in DOORS {
        let Some(mut desk) = desk(door, &format!("approval: ask\n{EVERY_BOOK_TOOL}")) else {
            return;
        };
        // Off while its call waits for you: allowing it runs nothing.
        *desk.calls.lock().unwrap() = vec![door.call("reading-list__add_book", titled("Emma"))];
        desk.app.send_to_orb(MEETINGS, "Add it.").unwrap();
        let prompt = ai::tool_prompt(&mut desk.app);
        assert!(
            desk.app
                .act_on_plugin("reading-list", PluginAction::SetEnabled(false))
        );
        crate::support::settle(&mut desk.app);
        desk.app
            .answer_ai_approval(&prompt, Some(ApprovalScope::Once))
            .unwrap();
        orbs::wait_for_runs(&mut desk.app, MEETINGS, 1);
        desk.runs = 1;
        assert!(!desk.has("Emma"), "{door:?}");
        desk.run(Vec::new(), None);
        assert!(!desk.system().contains("Plugin tools:"), "{door:?}");
    }
}

/// Send `message` in Chat and wait until its run ends, answering each
/// question with `answer`.
fn chat(app: &mut App, message: &str, provider: &Scripted, last: &str) -> Vec<String> {
    let local = app.ai_providers()[0].id.clone();
    ai::send(app, message, &local);
    let mut asked = Vec::new();
    loop {
        ai::wait_until(app, "the chat asks or answers", |app| {
            app.ai_tool_prompt().is_some() || ai::lines(app).iter().any(|line| line.contains(last))
        });
        let Some(prompt) = app.ai_tool_prompt() else {
            assert!(!provider.requests().is_empty());
            return asked;
        };
        asked.push(prompt.title.clone());
        app.answer_ai_approval(&prompt, Some(ApprovalScope::Once))
            .unwrap();
    }
}

fn chat_app(
    calls: Vec<(&'static str, Value)>,
    last: &'static str,
) -> Option<(App, Fixture, Arc<Scripted>, PluginFolder)> {
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.set_command_host(real_shell_host());
    let provider = crate::ai_plugins::calling(calls, last);
    app.set_ai_client(provider.clone());
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    let chat = with_chat(&mut app)?;
    Some((app, fixture, provider, chat))
}

/// "Add Dune to my reading list", from the message to the file. The person's
/// own reading list plugin, in TypeScript, passes this too: put its
/// component in place of the test plugin's.
#[test]
fn chat_adds_a_book_to_the_reading_list() {
    let Some((mut app, fixture, provider, _chat)) = chat_app(
        vec![
            command("noura-mcp search 'reading list'"),
            Door::Bash.call(
                "reading-list__add_book",
                json!({ "title": "Dune", "author": "Frank Herbert" }),
            ),
        ],
        "I added Dune.",
    ) else {
        return;
    };
    let Some(folder) = reading_list() else {
        return;
    };
    plugins::install_and_enable(&mut app, folder.path(), "reading-list");
    let asked = chat(
        &mut app,
        "Add Dune to my reading list",
        &provider,
        "I added Dune.",
    );
    assert_eq!(asked, [""; 0]);
    assert!(has_book(&fixture, "Dune"));
    let (_, file) = crate::support::files_recursive(&fixture.root)
        .into_iter()
        .find(|(path, _)| path.ends_with("Dune.md"))
        .unwrap();
    let file = String::from_utf8(file).unwrap();
    assert_eq!(
        ai::frontmatter(&file, "author").as_deref(),
        Some("Frank Herbert"),
        "{file}"
    );
    // The chat reads as the plugin's own words, not as a command.
    let shown = format!("{:?}", app.plugin_frame().page(ai::PAGE));
    assert!(shown.contains("Added\\u{2002}a book"), "{shown}");
}

#[test]
fn chat_creates_a_task_with_noura_s_own_tasks_plugin() {
    let Some((mut app, fixture, provider, _chat)) = chat_app(
        vec![Door::Bash.call("tasks__create", titled("Water the tomatoes"))],
        "I added it.",
    ) else {
        return;
    };
    let Some(_tasks) = tasks::with_tasks(&mut app) else {
        return;
    };
    app.set_ai_asks_before_changes(true).unwrap();
    let asked = chat(
        &mut app,
        "Remind me to water the tomatoes",
        &provider,
        "I added it.",
    );
    assert_eq!(asked, ["Create a task"]);
    assert!(fixture.exists("Tasks/Water the tomatoes.md"));
}

/// The chat that built a plugin can use it at once: the install says how,
/// since the prompt was written before.
#[test]
fn a_plugin_the_chat_just_built_works_in_the_same_chat() {
    let Some(component) = plugins::built("reading_list_plugin") else {
        return;
    };
    let Some((mut app, fixture, provider, _chat)) = chat_app(
        vec![
            (
                "install_plugin",
                json!({ "folder": "build/reading-list", "actions": [] }),
            ),
            Door::Bash.call("reading-list__add_book", titled("Dune")),
            Door::Bash.call("reading-list__share_list", json!({})),
        ],
        "I added Dune.",
    ) else {
        return;
    };
    crate::support::write(
        &fixture.root,
        "build/reading-list/plugin.toml",
        READING_LIST.as_bytes(),
    );
    crate::support::write(&fixture.root, "build/reading-list/plugin.wasm", &component);
    let asked = chat(
        &mut app,
        "Build a reading list and add Dune",
        &provider,
        "I added Dune.",
    );
    let told = provider.requests().last().unwrap().messages.join("\n");
    assert!(has_book(&fixture, "Dune"), "{told}");
    assert!(
        told.contains("noura-mcp call plugins <tool>") && told.contains("reading-list__add_book"),
        "{told}"
    );
    // Only the tool that leaves the workspace asks.
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(asked[0].contains("share_list"), "{asked:?}");
}

/// A person can't add an MCP server under the plugins' ID.
#[test]
fn no_mcp_server_takes_the_plugins_id() {
    let fixture = Fixture::new(&[]);
    let app = fixture.app_with(FakeSystem::new());
    let script = tempfile::tempdir().unwrap();
    let path = crate::mcp_bridge::write_mock_server(script.path(), "mock.py");
    assert!(
        app.save_mcp_server(crate::mcp_bridge::demo_config("plugins", &path))
            .is_err()
    );
}

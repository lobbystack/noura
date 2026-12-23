//! How far a chat's untrusted content reaches. What an earlier run of the
//! chat read counts for one thing, whether a plugin's fix installs without
//! a question (`ai_plugin_limits`). Every other gate judges the current run
//! alone. A message after one that used the web and Tasks would otherwise
//! ask before connector calls, commands and memory writes for the rest of
//! the chat.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use app_core::{AiOrbRunStatus, AiOrbState, App, PluginAction, approvals::ApprovalScope};
use serde_json::{Value, json};

use super::mcp_bridge::{demo_config, real_shell_host, write_mock_server};
use crate::support::{
    FakeSystem, Fixture, ai,
    commands::{self, Fake, FakeNet, Script},
    orbs::{self, MEETINGS, MEETINGS_FILE, MEMORY_FILE, Reply, Scripted},
    web::{FakeWeb, FakeWebClient},
};

const SECOND: &str = "user: Now";

struct Desk {
    app: App,
    system: Arc<FakeSystem>,
    fixture: Fixture,
}

/// An Orb in Auto whose file adds `lines`.
fn desk(lines: &str, window: Option<u32>, provider: Arc<Scripted>) -> Desk {
    let file = orbs::orb_file(
        MEETINGS,
        &format!("memory: '[[Memory]]'\napproval: auto\n{lines}"),
        "Check things.\n",
        "2026-11-01T10:00:00Z",
    );
    let fixture = Fixture::new(&[
        (MEETINGS_FILE, &file),
        (
            MEMORY_FILE,
            b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8m\ntype: note\n---\n- Ada owns the deck.\n",
        ),
    ]);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system.clone());
    app.act_on_plugin("orbs", PluginAction::SetEnabled(true));
    app.set_web_client(Arc::new(FakeWebClient(FakeWeb::new())));
    app.set_ai_client(provider);
    let mut local = ai::provider("Local", "ollama", "llama3", None);
    local.context_window = window;
    app.save_ai_provider(local).unwrap();
    Desk {
        app,
        system,
        fixture,
    }
}

/// A model that makes the calls of `first`, then uses the web and Tasks,
/// and makes the calls of `second` after your second message.
fn calling(first: Vec<(&'static str, Value)>, second: Vec<(&'static str, Value)>) -> Arc<Scripted> {
    let mut first = first;
    first.extend(untrusted());
    Scripted::new(move |request| {
        let start = request
            .messages
            .iter()
            .rposition(|line| line.starts_with("user:"))
            .unwrap();
        let done = request.messages[start..]
            .iter()
            .filter(|line| line.starts_with("tool: result"))
            .count();
        let calls = if request.messages[start].starts_with(SECOND) {
            &second
        } else {
            &first
        };
        match calls.get(done) {
            Some((tool, arguments)) => Reply::Call((*tool).to_owned(), arguments.clone()),
            None => Reply::Text("Done.".to_owned()),
        }
    })
}

/// An edit needs a read of the file first.
fn read_memory() -> (&'static str, Value) {
    ("read", json!({ "path": MEMORY_FILE }))
}

/// An edit that adds a line to the Orb's memory.
fn remember() -> (&'static str, Value) {
    (
        "edit",
        json!({
            "path": MEMORY_FILE,
            "edits": [{
                "oldText": "- Ada owns the deck.",
                "newText": "- Ada owns the deck.\n- Water the tomatoes."
            }]
        }),
    )
}

fn untrusted() -> Vec<(&'static str, Value)> {
    vec![
        ("web_search", json!({ "query": "tomato care" })),
        ("tasks__list", json!({})),
    ]
}

impl Desk {
    /// Send `message`, allow each question for an hour, and give their
    /// titles once run `count` ended.
    fn send(&mut self, message: &str, count: usize) -> Vec<String> {
        self.app.send_to_orb(MEETINGS, message).unwrap();
        let asked = std::cell::RefCell::new(Vec::new());
        loop {
            ai::wait_until(&mut self.app, "the run asks or ends", |app| {
                app.ai_tool_prompt().is_some() || ended(app, count)
            });
            let Some(prompt) = self.app.ai_tool_prompt() else {
                return asked.into_inner();
            };
            asked.borrow_mut().push(prompt.title.clone());
            self.app
                .answer_ai_approval(&prompt, Some(ApprovalScope::Hour))
                .unwrap();
        }
    }

    /// Send the message whose run uses the web and Tasks. Noura offers a
    /// run no plugin tools now, so the call to Tasks fails; its result and
    /// the run's record then change to what a version that did left.
    fn first(&mut self) -> Vec<String> {
        let asked = self.send("Look around.", 1);
        let root = &self.fixture.root;
        let (path, text) = ai::chat_files(root)
            .into_iter()
            .find(|(_, text)| {
                ai::frontmatter(text, "kind").as_deref() == Some("tool-result")
                    && ai::frontmatter(text, "tool_name").as_deref() == Some("tasks__list")
            })
            .expect("the call has a result");
        let (front, _) = text[4..].split_once("\n---\n").unwrap();
        let front: Vec<&str> = front
            .lines()
            .map(|line| match line.split_once(':') {
                Some(("status", _)) => "status: completed",
                Some(("error_code", _)) => "error_code: null",
                _ => line,
            })
            .collect();
        let result = json!({ "tasks": [{ "title": "Water" }], "untrusted": "plugin" });
        let text = format!("---\n{}\n---\n{result}\n", front.join("\n"));
        std::fs::write(root.join(path), text).unwrap();
        let (path, record) = orbs::run_files(root).remove(0);
        assert!(record.contains("- label: web"), "{record}");
        let entry = "untrusted:\n- label: plugin\n  source: Tasks\n  step: 2\n";
        let record = record.replacen("untrusted:\n", entry, 1);
        std::fs::write(root.join(path), record).unwrap();
        let chat = &self.app.orb_runs(MEETINGS, 9).unwrap()[0].thread;
        let engine = self.app.workspace_engine().unwrap();
        let read = engine.read_chat(chat).unwrap();
        assert!(
            read.messages.iter().any(|message| {
                message.content.contains("Water")
                    && message.status == local_core::ChatMessageStatus::Completed
            }),
            "the chat holds the Tasks result"
        );
        asked
    }

    fn result(&self, holds: &str) -> bool {
        ai::message_files(&self.fixture.root)
            .iter()
            .any(|text| text.contains("tool-result") && text.contains(holds))
    }
}

fn ended(app: &App, count: usize) -> bool {
    app.orb_runs(MEETINGS, 9).is_ok_and(|runs| {
        runs.len() == count && runs.iter().all(|run| run.status != AiOrbRunStatus::Running)
    }) && app.orbs().is_ok_and(|orbs| {
        orbs.iter()
            .all(|orb| orb.id != MEETINGS || orb.state != AiOrbState::Working)
    })
}

#[test]
#[cfg_attr(
    windows,
    ignore = "noura-mcp is a script PowerShell can't run, so it does nothing on Windows"
)]
fn a_later_run_calls_a_connector_without_a_question() {
    let scripts = tempfile::tempdir().unwrap();
    let script = write_mock_server(scripts.path(), "mock_mcp.py");
    let provider = calling(
        Vec::new(),
        vec![(
            "bash",
            json!({ "command": "noura-mcp call demo read_widget '{\"name\":\"alpha\"}'" }),
        )],
    );
    let mut desk = desk(
        "tools:\n- '*'\nwrites:\n- '*'\nconnectors:\n- demo\ncode: true\n",
        None,
        provider,
    );
    desk.app.set_command_host(real_shell_host());
    desk.app
        .save_mcp_server(demo_config("demo", &script))
        .unwrap();
    desk.app
        .set_mcp_secret("demo", "DEMO_MCP_SECRET", "s3cret")
        .unwrap();
    assert!(desk.first().is_empty());
    let asked = desk.send("Now make a widget.", 2);
    assert!(asked.is_empty(), "{asked:?}");
    assert!(
        desk.result("alpha"),
        "the call went out: {:#?}",
        ai::message_files(&desk.fixture.root)
    );
}

#[test]
fn a_later_run_reaches_an_allowed_host_and_remembers_without_a_question() {
    let news = (
        "bash",
        json!({ "command": "curl -s https://news.example/" }),
    );
    let provider = calling(vec![news.clone()], vec![read_memory(), remember(), news]);
    let mut desk = desk(
        "tools:\n- '*'\nwrites:\n- '*'\ncode: true\n",
        None,
        provider,
    );
    let fake = Fake::new(&desk.system, |started| {
        Script::prints(
            commands::fetch(started, "news.example").unwrap_or_else(|error| error.to_string()),
            0,
        )
    });
    let net = FakeNet::new("News.");
    desk.app
        .set_command_host(fake.host(orb_runtime::SandboxStatus::Sandboxed, &net));
    assert_eq!(desk.first(), ["Reach news.example"], "you allow an hour");
    let asked = desk.send("Now check again.", 2);
    assert!(asked.is_empty(), "{asked:?}");
    let memory = String::from_utf8(desk.fixture.read(MEMORY_FILE)).unwrap();
    assert!(memory.contains("Water the tomatoes"), "{memory}");
    assert_eq!(fake.started().len(), 2);
}

#[test]
fn a_later_run_saves_to_memory_before_a_summary() {
    let flushes = Arc::new(AtomicUsize::new(0));
    let counted = flushes.clone();
    let provider = Scripted::new(move |request| {
        let joined = request.messages.join("\n");
        if joined.contains("Pre-compaction memory flush") {
            counted.fetch_add(1, Ordering::SeqCst);
            return Reply::Call(
                "edit".to_owned(),
                json!({
                    "path": MEMORY_FILE,
                    "edits": [{
                        "oldText": "- Ada owns the deck.",
                        "newText": "- Ada owns the deck.\n- Release date is Friday."
                    }]
                }),
            );
        }
        if joined.contains("CONTEXT CHECKPOINT") {
            return Reply::Text("Summary of prior turns.".to_owned());
        }
        let done = joined.matches("tool: result").count();
        match untrusted().get(done) {
            Some((tool, arguments)) if !joined.contains(SECOND) => {
                Reply::Call((*tool).to_owned(), arguments.clone())
            }
            _ => Reply::Text("Long reply ".repeat(400)),
        }
    });
    let mut desk = desk(
        "tools:\n- read\n- edit\n- write\n- web_search\nwrites: []\n",
        Some(4_000),
        provider,
    );
    assert!(desk.first().is_empty());
    assert_eq!(flushes.load(Ordering::SeqCst), 0);
    assert!(desk.send("Now sum up.", 2).is_empty());
    assert_eq!(flushes.load(Ordering::SeqCst), 1);
    let memory = String::from_utf8(desk.fixture.read(MEMORY_FILE)).unwrap();
    assert!(memory.contains("Release date is Friday."), "{memory}");
}

/// The run's own record is read through the index, which a healthy run can
/// miss for a moment, so a memory write doesn't ask when it can't be read.
/// With the record gone for good the run ends, since Noura notes a change
/// there first.
#[test]
fn a_run_whose_record_went_asks_nothing_before_a_memory_write() {
    let root = Arc::new(std::sync::OnceLock::<std::path::PathBuf>::new());
    let held = root.clone();
    let provider = Scripted::new(move |request| {
        let results = request.messages.iter();
        let (tool, arguments) = match results
            .filter(|line| line.starts_with("tool: result"))
            .count()
        {
            0 => read_memory(),
            1 => remember(),
            _ => return Reply::Text("Done.".to_owned()),
        };
        let root = held.get().unwrap();
        if tool == "edit" {
            let records = orbs::run_files(root);
            assert_eq!(records.len(), 1);
            std::fs::remove_file(root.join(&records[0].0)).unwrap();
        }
        Reply::Call(tool.to_owned(), arguments)
    });
    let mut desk = desk("tools:\n- '*'\nwrites:\n- '*'\n", None, provider.clone());
    root.set(desk.fixture.root.clone()).unwrap();
    desk.app.send_to_orb(MEETINGS, "Note this.").unwrap();
    ai::wait_until(&mut desk.app, "the write is over", |app| {
        assert_eq!(app.ai_tool_prompt(), None);
        provider.requests().len() >= 2
            && app
                .orbs()
                .unwrap()
                .iter()
                .all(|orb| orb.state != AiOrbState::Working)
    });
}

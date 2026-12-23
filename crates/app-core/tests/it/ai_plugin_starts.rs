//! Who started a run decides whether a plugin its AI built asks first. In
//! Auto, a run you started by a message of yours installs whatever you had
//! it build, and the chat says afterwards what that can do. Any other run
//! asks, and nothing a file, a plugin or a connected app says can pass for
//! a message of yours.

use std::time::Duration;

use app_core::{AiRunStop, App, approvals::ApprovalScope};
use local_core::Person;
use serde_json::{Value, json};

use super::suggested::suggestions;
use super::{
    ai_plugin_limits::{Gate, OWN, TASKS, declare, install, plant, shape, version},
    ai_plugins::{
        FORECAST, ORB, PAGES, READS, build, calling, drive, installing, launch, row, send, told,
        with_chat, workspace,
    },
};
use crate::support::{
    Fixture, ai, orbs, plugins,
    web::{FakeWeb, FakeWebClient},
};

const SCHEDULE: &str = "triggers:\n- schedule 0 * * * *\n";
const YES: Option<ApprovalScope> = Some(ApprovalScope::Once);

/// A workspace with a build that wants the network, or none when the test
/// plugins aren't built.
fn reaching(lines: &str) -> Option<Fixture> {
    let fixture = workspace(lines);
    build(&fixture, "hello_plugin", "beds", &[PAGES, FORECAST])?;
    Some(fixture)
}

fn wait_for_stop(app: &mut App) {
    plugins::wait_until(app, "the run stops", |app| app.ai_runs_stopped() > 0);
    std::thread::sleep(Duration::from_millis(150));
}

/// The run record on disk, as its path and text.
fn on_disk(fixture: &Fixture) -> (std::path::PathBuf, String) {
    let (path, bytes) = crate::support::files_recursive(&fixture.root)
        .into_iter()
        .find(|(_, bytes)| String::from_utf8_lossy(bytes).contains("\ntype: orb-run\n"))
        .expect("the run has a record");
    (
        fixture.root.join(path),
        String::from_utf8(bytes).expect("a record is text"),
    )
}

/// Whatever it needs, a plugin you had it build installs without a
/// question, also from an Orb you limited.
#[test]
fn your_run_installs_whatever_the_plugin_needs() {
    let limited = "reads:\n- '[[Memory]]'\nwrites: []\n";
    for (lines, capability) in [
        ("", FORECAST),
        ("", "name = \"ai\""),
        ("", "name = \"speech\""),
        ("", "name = \"paste\""),
        ("", "name = \"commands\"\ntargets = [\"calendar/create\"]"),
        (limited, READS),
        (limited, OWN),
        (limited, TASKS),
    ] {
        let fixture = workspace(lines);
        let Some(folder) = build(&fixture, "hello_plugin", "beds", &[PAGES, capability]) else {
            return;
        };
        let (mut app, _) = launch(&fixture, installing("beds"));
        assert!(send(&mut app, None).is_empty(), "{lines}{capability}");
        assert!(row(&app, "beds").unwrap().installed, "{lines}{capability}");
        // So does an update, in a run of its own, that adds a host.
        let more = "name = \"network\"\nhosts = [\"other.example\", \"api.example.com\"]";
        let wants: &[&str] = if capability == FORECAST {
            &[PAGES, more]
        } else {
            &[PAGES, capability, more]
        };
        declare(&folder, "beds", "0.2.0", wants);
        assert!(send(&mut app, None).is_empty(), "{lines}{capability}");
        assert_eq!(version(&app, "beds").as_deref(), Some("0.2.0"));
    }
}

/// Files of a type it takes over, folders private to some members and what
/// the chat read on the web change nothing about that.
#[test]
fn your_run_asks_nothing_whatever_is_there() {
    let fixture = workspace("writes:\n- '*'\n");
    let Some(folder) = build(
        &fixture,
        "shape_plugin",
        "beds",
        &[PAGES, READS, OWN, FORECAST],
    ) else {
        return;
    };
    shape(&folder, "@types@", "bed plant");
    std::fs::write(fixture.root.join("Fern.md"), plant(1)).unwrap();
    let provider = calling(
        vec![
            ("web_search", json!({ "query": "tomato care" })),
            install("beds"),
        ],
        "Done.",
    );
    let (mut app, _) = launch(&fixture, provider.clone());
    app.set_web_client(std::sync::Arc::new(FakeWebClient(FakeWeb::new())));
    let own = "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1".to_owned();
    let me = Person {
        account: own.clone(),
        label: own.clone(),
    };
    let other = Person {
        account: "b2".repeat(16),
        label: "Ada".to_owned(),
    };
    app.workspace_engine().unwrap().set_sync_people(
        true,
        Some(own),
        vec![me.clone(), other],
        vec![("11".repeat(16), vec![me])],
    );
    assert!(send(&mut app, None).is_empty());
    assert!(row(&app, "beds").unwrap().running, "{}", told(&provider));
    // The result says what the plugin can do, for the step in the chat.
    let said = told(&provider);
    let (_, said) = said.split_once('{').unwrap();
    let said: Value = serde_json::from_str(&format!("{{{said}")).unwrap();
    assert_eq!(
        said["can_do"],
        json!({ "reads": true, "shares": true, "hosts": ["api.example.com"], "files": 1 })
    );
}

/// The same in Chat, whose step says afterwards what the plugin can do. An
/// update says what it added, and nothing when that's nothing.
#[test]
fn the_step_says_what_the_plugin_can_do() {
    let fixture = workspace("");
    let Some(folder) = build(&fixture, "hello_plugin", "beds", &[PAGES]) else {
        return;
    };
    let (mut app, _) = launch(&fixture, installing("beds"));
    let Some(_chat) = with_chat(&mut app) else {
        return;
    };
    let local = app.ai_providers()[0].id.clone();
    let more = "name = \"network\"\nhosts = [\"api.example.com\", \"other.example\"]";
    for (count, wants, line) in [
        (1, vec![PAGES], None),
        (
            2,
            vec![PAGES, READS, FORECAST],
            Some("New: reads your notes. Connects to api.example.com."),
        ),
        (3, vec![PAGES, READS, FORECAST], None),
        (
            4,
            vec![PAGES, READS, more],
            Some("New: connects to other.example."),
        ),
    ] {
        declare(&folder, "beds", &format!("0.{count}.0"), &wants);
        ai::send(&mut app, "Build it.", &local);
        plugins::wait_until(&mut app, "the turn ends", |app| {
            let lines = ai::lines(app);
            assert_eq!(app.ai_tool_prompt(), None);
            lines.iter().filter(|line| *line == "md: Done.").count() == count
        });
        let words = if count == 1 { "Added" } else { "Updated" };
        let steps = super::ai_plugins::nodes(&app);
        let step = steps
            .iter()
            .rfind(|(_, said)| *said == format!("{words}\u{2002}beds"))
            .unwrap_or_else(|| panic!("{steps:?}"));
        assert_eq!(app.line_under_step(&step.0).as_deref(), line, "{count}");
    }
}

/// An install stands on a line of its own among the other steps.
#[test]
fn no_group_of_steps_hides_an_install() {
    let Some(fixture) = reaching("") else {
        return;
    };
    let read = ("read", json!({ "path": "Orbs/Builder/Memory.md" }));
    let (mut app, _) = launch(
        &fixture,
        calling(
            vec![
                read.clone(),
                read.clone(),
                install("beds"),
                read.clone(),
                read,
            ],
            "Done.",
        ),
    );
    let run = app.send_to_orb(ORB, "Build it.").unwrap();
    drive(&mut app, 0, None);
    for (locale, words, line) in [
        ("en-US", "Added\u{2002}beds", "Connects to api.example.com."),
        (
            "fr-CA",
            "Ajouté :\u{2002}beds",
            "Se connecte à api.example.com.",
        ),
        (
            "es-MX",
            "Agregado:\u{2002}beds",
            "Se conecta a api.example.com.",
        ),
    ] {
        let flow = app.ai_chats("orbs").chat_flow(&run.chat, locale).unwrap();
        let groups: Vec<_> = flow
            .iter()
            .filter_map(|item| match item {
                plugin_host::AiFlowItem::Steps(group) => Some(group),
                _ => None,
            })
            .collect();
        assert_eq!(groups.len(), 3, "{groups:?}");
        assert_eq!(groups[1].words, words);
        assert_eq!(app.line_under_step(&groups[1].id).as_deref(), Some(line));
        // It shows once, also when the step opens.
        assert_eq!(app.line_under_step(&groups[1].steps[0].id), None);
        assert_eq!(app.line_under_step(&groups[0].id), None);
    }
}

/// Your run goes on after a quit as yours.
#[test]
fn a_run_taken_up_after_a_quit_stays_yours() {
    for listed in [true, false] {
        let Some(fixture) = reaching("") else {
            return;
        };
        let provider = calling(
            vec![
                ("read", json!({ "path": "Orbs/Builder/Memory.md" })),
                install("beds"),
            ],
            "Done.",
        );
        let (mut app, _) = launch(&fixture, provider.clone());
        app.stop_ai_runs_at(Some(AiRunStop::BeforeResult));
        app.send_to_orb(ORB, "Build it.").unwrap();
        wait_for_stop(&mut app);
        drop(app);
        if !listed {
            // Without this device's own list, the file's word isn't enough.
            std::fs::remove_file(fixture.app_data.path().join("your-runs.json")).unwrap();
        }
        let (mut app, _) = launch(&fixture, provider);
        app.check_orbs();
        let asked = drive(&mut app, 0, YES);
        assert_eq!(asked.len(), usize::from(!listed), "{asked:?}");
        assert!(row(&app, "beds").unwrap().running);
    }
}

/// Your answer to its question continues your run, and leaves a scheduled
/// one what it was.
#[test]
fn your_answer_makes_no_other_run_yours() {
    for (yours, by) in [(true, "orbs"), (true, "tasks"), (false, "orbs")] {
        let Some(fixture) = reaching(SCHEDULE) else {
            return;
        };
        let provider = orbs::Scripted::new(|request| {
            let done = request.messages.iter();
            let done = done.filter(|line| line.starts_with("tool: result")).count();
            let answered = request
                .messages
                .iter()
                .any(|line| line.starts_with("user: Green"));
            match (answered, done) {
                (false, _) => orbs::Reply::Call(
                    "ask".to_owned(),
                    json!({ "question": "Which color?", "choices": ["Green", "Red"] }),
                ),
                (true, 1) => orbs::Reply::Call(install("beds").0.to_owned(), install("beds").1),
                _ => orbs::Reply::Text("Done.".to_owned()),
            }
        });
        let (mut app, _) = launch(&fixture, provider);
        if yours {
            app.send_to_orb(ORB, "Build it.").unwrap();
        } else {
            app.check_orbs();
        }
        plugins::wait_until(&mut app, "it asks which", |app| {
            !app.ai_waiting_questions().is_empty()
        });
        let run = app.ai_waiting_questions()[0].run.clone();
        if by == "orbs" {
            app.answer_ai_question(&run, "Green").unwrap();
        } else {
            app.ai_chats(by).send_to_orb(ORB, "Green").unwrap();
        }
        let asked = drive(&mut app, 0, YES);
        let asks = !(yours && by == "orbs");
        assert_eq!(asked.len(), usize::from(asks), "{yours} {by}: {asked:?}");
        assert!(row(&app, "beds").unwrap().running);
    }
}

/// A run stays what it was started as when you write to it. One of yours
/// that takes another plugin's message isn't yours anymore.
#[test]
fn a_message_while_a_run_works_never_makes_it_yours() {
    for (yours, by, asks) in [
        (false, "orbs", true),
        (true, "orbs", false),
        (true, "tasks", true),
    ] {
        let Some(fixture) = reaching(SCHEDULE) else {
            return;
        };
        let read = ("read", json!({ "path": "Orbs/Builder/Memory.md" }));
        // Your message is the last one, so its calls count from there.
        let provider = orbs::Scripted::new(move |request| {
            let messages = request.messages.join("\n");
            let done = messages.matches("tool: result").count();
            match done {
                0 => orbs::Reply::Call(read.0.to_owned(), read.1.clone()),
                1 => orbs::Reply::Call(install("beds").0.to_owned(), install("beds").1),
                _ => orbs::Reply::Text("Done.".to_owned()),
            }
        });
        let (mut app, _) = launch(&fixture, provider.clone());
        let gate = Gate::at(&mut app, "read");
        if yours {
            app.send_to_orb(ORB, "Build it.").unwrap();
        } else {
            app.check_orbs();
        }
        gate.wait();
        let thread = |app: &App| app.ai_chats("orbs").read_orb(ORB).ok()?.1;
        plugins::wait_until(&mut app, "its thread is there", |app| thread(app).is_some());
        app.ai_chats(by)
            .send_along(plugin_host::AiRequest {
                chat: thread(&app).unwrap().id,
                provider: app.ai_providers()[0].id.clone(),
                message: "Make it green.".to_owned(),
                tools: Vec::new(),
            })
            .unwrap();
        gate.open();
        let asked = drive(&mut app, 0, YES);
        assert_eq!(app.orb_runs(ORB, 9).unwrap().len(), 1, "one run took it");
        let last = provider.requests().pop().unwrap().messages.join("\n");
        assert!(last.contains("Make it green."), "{last}");
        assert_eq!(asked.len(), usize::from(asks), "{yours} {by}: {asked:?}");
        assert!(row(&app, "beds").unwrap().running);
    }
}

/// What a plugin sends, Run now and a suggestion start runs with words you
/// didn't type, though their records say `you`.
#[test]
fn a_run_with_words_you_did_not_type_asks() {
    for start in ["plugin", "plugin chat", "run now", "suggestion"] {
        let Some(fixture) = reaching("") else {
            return;
        };
        crate::support::write(
            &fixture.root,
            "Orbs/Suggested.md",
            suggestions(&[("Build it", "You have beds")])
                .serialize()
                .as_bytes(),
        );
        let (mut app, _) = launch(&fixture, installing("beds"));
        let chats = app.ai_chats("tasks");
        match start {
            "plugin" => _ = chats.send_to_orb(ORB, "Build it.").unwrap(),
            "plugin chat" => {
                let chat = chats.create_chat().unwrap().id;
                chats
                    .send(plugin_host::AiRequest {
                        chat,
                        provider: app.ai_providers()[0].id.clone(),
                        message: "Build it.".to_owned(),
                        tools: Vec::new(),
                    })
                    .unwrap();
            }
            "run now" => _ = app.ai_chats("orbs").run_orb(ORB).unwrap(),
            _ => _ = app.start_ai_suggestion("Build it").unwrap(),
        }
        plugins::wait_until(&mut app, "it asks", |app| app.ai_tool_prompt().is_some());
        let (_, record) = on_disk(&fixture);
        assert!(record.contains("started_by: you"), "{start}: {record}");
        assert_eq!(row(&app, "beds"), None, "{start}");
        let prompt = app.ai_tool_prompt().unwrap();
        app.answer_ai_approval(&prompt, None).unwrap();
        crate::support::settle(&mut app);
    }
}

/// A record that says `you`, or can't be read, makes no run yours.
#[test]
fn a_changed_record_makes_no_run_yours() {
    for change in ["file", "app", "yours, unreadable", "yours, says schedule"] {
        let Some(fixture) = reaching(SCHEDULE) else {
            return;
        };
        let (mut app, _) = launch(&fixture, installing("beds"));
        let gate = Gate::on(&mut app);
        if change.starts_with("yours") {
            app.send_to_orb(ORB, "Build it.").unwrap();
        } else {
            app.check_orbs();
        }
        gate.wait();
        let (path, record) = on_disk(&fixture);
        match change {
            "file" => {
                let forged = record.replace("started_by: schedule", "started_by: you");
                assert_ne!(forged, record);
                std::fs::write(&path, forged).unwrap();
            }
            "app" => {
                // What an app connected to Noura's MCP server may do.
                let run = app.orb_runs(ORB, 1).unwrap()[0].id.clone();
                let engine = app.workspace_engine().unwrap();
                let changes = app_core::NoteChanges {
                    properties: [("started_by".to_owned(), json!("you"))].into(),
                    expected_revision: engine.read_object(&run).unwrap().revision,
                    ..Default::default()
                };
                let workspace = app.workspace().unwrap();
                assert!(workspace.update_note(&run, &changes).is_err());
            }
            "yours, unreadable" => std::fs::write(&path, "---\nid: [\n---\n").unwrap(),
            _ => std::fs::write(
                &path,
                record.replace("started_by: you", "started_by: schedule"),
            )
            .unwrap(),
        }
        crate::support::settle(&mut app);
        gate.open();
        plugins::wait_until(&mut app, "it asks", |app| app.ai_tool_prompt().is_some());
        assert_eq!(row(&app, "beds"), None, "{change}");
        let prompt = app.ai_tool_prompt().unwrap();
        app.answer_ai_approval(&prompt, None).unwrap();
        crate::support::settle(&mut app);
    }
}

/// A scheduled run in the thread you write in is judged by its own start,
/// before and after a run of yours.
#[test]
fn a_scheduled_run_in_your_thread_still_asks() {
    let Some(fixture) = reaching(SCHEDULE) else {
        return;
    };
    let folder = fixture.root.join("build/beds");
    let (mut app, system) = launch(&fixture, installing("beds"));
    app.check_orbs();
    assert_eq!(drive(&mut app, 0, None).len(), 1);
    assert!(send(&mut app, None).is_empty());
    declare(&folder, "beds", "0.2.0", &[PAGES, FORECAST]);
    system.advance(Duration::from_secs(60 * 60));
    app.check_orbs();
    assert_eq!(drive(&mut app, 2, None).len(), 1);
    assert_eq!(version(&app, "beds").as_deref(), Some("0.1.0"));
}

/// A run that waited for any device to take it, as one you sent to another
/// device or moved, asks wherever it runs.
#[test]
fn a_run_that_was_queued_asks() {
    let Some(fixture) = reaching("") else {
        return;
    };
    let provider = calling(
        vec![
            ("read", json!({ "path": "Orbs/Builder/Memory.md" })),
            install("beds"),
        ],
        "Done.",
    );
    let (mut app, _) = launch(&fixture, provider.clone());
    app.stop_ai_runs_at(Some(AiRunStop::BeforeResult));
    app.send_to_orb(ORB, "Build it.").unwrap();
    wait_for_stop(&mut app);
    drop(app);
    let (path, record) = on_disk(&fixture);
    let queued = record.replace("status: running", "status: queued");
    assert_ne!(queued, record);
    std::fs::write(path, queued).unwrap();
    let (mut app, _) = launch(&fixture, provider);
    app.check_orbs();
    plugins::wait_until(&mut app, "it asks", |app| app.ai_tool_prompt().is_some());
    assert_eq!(row(&app, "beds"), None);
    assert_eq!(drive(&mut app, 0, YES).len(), 1);
}

/// Resume answers your last message again: yours when you press it and the
/// message was, and not when a plugin asks for it or sent the message.
#[test]
fn a_retry_is_yours_only_with_your_message() {
    for (sent, resumed, asks) in [
        ("chat", "chat", false),
        ("chat", "tasks", true),
        ("tasks", "chat", true),
    ] {
        let Some(fixture) = reaching("") else {
            return;
        };
        // The first run stops at its first call, and the retry installs.
        let read = ("read", json!({ "path": "Orbs/Builder/Memory.md" }));
        let (mut app, _) = launch(&fixture, calling(vec![read, install("beds")], "Done."));
        let provider = app.ai_providers()[0].id.clone();
        let gate = Gate::at(&mut app, "read");
        let chat = app.ai_chats(sent).create_chat().unwrap().id;
        let run = app
            .ai_chats(sent)
            .send(plugin_host::AiRequest {
                chat: chat.clone(),
                provider: provider.clone(),
                message: "Build it.".to_owned(),
                tools: Vec::new(),
            })
            .unwrap();
        gate.wait();
        app.stop_ai_run(&run.id).unwrap();
        gate.open();
        plugins::wait_until(&mut app, "it stops", |_| {
            on_disk(&fixture).1.contains("status: cancelled")
        });
        assert_eq!(row(&app, "beds"), None);
        app.ai_chats(resumed)
            .resume(&chat, &provider, Vec::new())
            .unwrap();
        plugins::wait_until(&mut app, "it asks or installs", |app| {
            app.ai_tool_prompt().is_some() || row(app, "beds").is_some_and(|row| row.running)
        });
        assert_eq!(
            app.ai_tool_prompt().is_some(),
            asks,
            "{sent}, then {resumed}"
        );
        if let Some(prompt) = app.ai_tool_prompt() {
            app.answer_ai_approval(&prompt, None).unwrap();
        }
        crate::support::settle(&mut app);
    }
}

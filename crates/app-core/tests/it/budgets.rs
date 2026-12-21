//! Budgets (ADR 0010): every run, a plain chat's too, has 50 answers, 30
//! minutes of work, 2,000,000 tokens read and 200,000 written, and 3
//! denials in a row. A run that reaches one ends `waiting`, says which,
//! and Continue takes the same run up with one more budget, after a quit
//! too. A new message to the chat cancels a waiting run.

use crate::support;
use std::{path::Path, sync::Arc};

use app_core::{AiOrbRunStatus, AiRunLimit, App};
use serde_json::json;
use support::{
    FakeSystem, Fixture,
    ai::{self, FakeProvider},
    counting::Counting,
    orbs::{self, MEETINGS},
    plugins::PluginFolder,
};

/// The run records under `folder`, by path, with their text.
fn records(root: &Path, folder: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    walk(&root.join(folder), root, &mut found);
    found.retain(|(path, _)| path.contains("/Runs/"));
    found.sort();
    found
}

fn walk(folder: &Path, root: &Path, found: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, root, found);
        } else {
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            found.push((relative, std::fs::read_to_string(&path).unwrap_or_default()));
        }
    }
}

/// Check each `key: value` of the run record `record`.
fn assert_record(record: &str, expected: &[(&str, &str)]) {
    for (key, value) in expected {
        assert_eq!(
            ai::frontmatter(record, key).as_deref(),
            Some(*value),
            "{key}: {record}"
        );
    }
}

/// The AI plugin on in a workspace with one note, talking to `provider`
/// through the provider Local, with the plugin's folder, or `None` when
/// the plugin isn't built.
fn chat_app(fixture: &Fixture, provider: Arc<Counting>) -> Option<(App, String, PluginFolder)> {
    let mut app = fixture.app_with(FakeSystem::new());
    let plugin = ai::with_ai(&mut app, &FakeProvider::new())?;
    app.set_ai_client(provider);
    let id = app
        .save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    support::settle(&mut app);
    Some((app, id, plugin))
}

/// Send a message that has the model list the notes `asks` times, and
/// wait until the run stops at its round budget.
fn run_to_the_limit(app: &mut App, provider: &str) {
    ai::send(app, "List my notes again and again.", provider);
    ai::wait_until(app, "the run waits", |app| {
        ai::buttons(app).contains(&"Continue".to_owned())
    });
}

#[test]
fn a_plain_chat_stops_at_its_round_budget() {
    let fixture = Fixture::new(&[("Notes/Garden.md", b"Tomatoes.\n")]);
    let provider = Counting::reporting(60, "noura__list_notes", json!({}), 100, 10);
    let Some((mut app, id, _plugin)) = chat_app(&fixture, provider.clone()) else {
        return;
    };

    run_to_the_limit(&mut app, &id);

    assert_eq!(provider.answers().len(), 50);
    assert!(
        ai::lines(&app).contains(&"Took 50 steps".to_owned()),
        "{:?}",
        ai::lines(&app)
    );
    let records = records(&fixture.root, "Chats");
    assert_eq!(records.len(), 1, "{records:?}");
    assert_record(
        &records[0].1,
        &[
            ("status", "waiting"),
            ("limit", "rounds"),
            ("step", "50"),
            ("budgets", "1"),
            ("tool_calls", "50"),
            ("input_tokens", "5000"),
            ("output_tokens", "500"),
            ("error_code", "null"),
        ],
    );
    let waiting = app.ai_waiting_runs();
    assert_eq!(waiting.len(), 1, "{waiting:?}");
    assert_eq!(waiting[0].limit, AiRunLimit::Rounds);
    assert_eq!(waiting[0].line, "Took 50 steps");
    assert_eq!(waiting[0].orb, workspace_format::orb::DEFAULT_ORB_ID);
}

#[test]
fn continue_grants_another_budget() {
    let fixture = Fixture::new(&[("Notes/Garden.md", b"Tomatoes.\n")]);
    let provider = Counting::new(60, "noura__list_notes", json!({}));
    let Some((mut app, id, _plugin)) = chat_app(&fixture, provider.clone()) else {
        return;
    };
    run_to_the_limit(&mut app, &id);
    let run = app.ai_waiting_runs()[0].run.clone();

    ai::press(&mut app, "continue");
    ai::wait_until(&mut app, "the answer ends", |app| {
        ai::lines(app).contains(&"md: Done.".to_owned())
            && !ai::buttons(app).contains(&"Stop".to_owned())
    });

    // The same run went on: ten more answers asked for the tool, and the
    // eleventh answered.
    assert_eq!(provider.answers().len(), 61);
    assert_eq!(app.ai_plugin_starts("chat"), ["send", "resume"]);
    assert!(!ai::buttons(&app).contains(&"Continue".to_owned()));
    let records = records(&fixture.root, "Chats");
    assert_eq!(records.len(), 1, "{records:?}");
    assert!(records[0].0.ends_with(&format!("/{run}.md")), "{records:?}");
    assert_record(
        &records[0].1,
        &[
            ("status", "succeeded"),
            ("limit", "null"),
            ("step", "61"),
            ("budgets", "2"),
            ("tool_calls", "60"),
        ],
    );
    assert!(app.ai_waiting_runs().is_empty());
    // Your message went out once.
    let mine = ai::message_files(&fixture.root)
        .into_iter()
        .filter(|text| ai::frontmatter(text, "kind").as_deref() == Some("user"))
        .count();
    assert_eq!(mine, 1);
}

#[test]
fn a_new_message_cancels_the_waiting_run() {
    let fixture = Fixture::new(&[("Notes/Garden.md", b"Tomatoes.\n")]);
    let provider = Counting::new(50, "noura__list_notes", json!({}));
    let Some((mut app, id, _plugin)) = chat_app(&fixture, provider) else {
        return;
    };
    run_to_the_limit(&mut app, &id);

    ai::send(&mut app, "Never mind. What's in Garden?", &id);
    ai::wait_until(&mut app, "the answer ends", |app| {
        ai::lines(app).contains(&"md: Done.".to_owned())
            && !ai::buttons(app).contains(&"Stop".to_owned())
    });

    let statuses: Vec<Option<String>> = records(&fixture.root, "Chats")
        .iter()
        .map(|(_, text)| ai::frontmatter(text, "status"))
        .collect();
    assert_eq!(statuses.len(), 2);
    assert!(
        statuses.contains(&Some("cancelled".to_owned())),
        "{statuses:?}"
    );
    assert!(
        statuses.contains(&Some("succeeded".to_owned())),
        "{statuses:?}"
    );
    assert!(app.ai_waiting_runs().is_empty());
}

#[test]
fn an_orb_run_continues_after_a_quit() {
    let fixture = {
        let files = orbs::meetings(&["noura__read"], &[], "2026-11-01T10:00:00Z");
        let files: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
            .collect();
        Fixture::new(&files)
    };
    let app_with = |provider: Arc<Counting>| {
        let mut app = fixture.app_with(FakeSystem::new());
        app.set_ai_client(provider);
        if app.ai_providers().is_empty() {
            app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
                .unwrap();
        }
        app
    };
    let reads = |asks| Counting::new(asks, "noura__read", json!({ "link": "Memory" }));
    {
        let mut app = app_with(reads(55));
        app.send_to_orb(MEETINGS, "Read your memory over and over.")
            .unwrap();
        let runs = orbs::wait_for_runs(&mut app, MEETINGS, 1);
        // The `ai` interface reads a waiting run as interrupted.
        assert_eq!(runs[0].status, AiOrbRunStatus::Interrupted, "{runs:?}");
        app.close_window();
    }
    assert_record(
        &orbs::run_files(&fixture.root)[0].1,
        &[("status", "waiting"), ("limit", "rounds"), ("step", "50")],
    );

    // A quit leaves it waiting: Noura doesn't take it up by itself. Five
    // reads are left.
    let provider = reads(5);
    let mut app = app_with(provider.clone());
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    app.check_orbs();
    let waiting = app.ai_waiting_runs();
    assert_eq!(waiting.len(), 1, "{waiting:?}");
    assert!(provider.seen().is_empty());

    app.continue_ai_run(&waiting[0].run).unwrap();
    support::wait_until(&mut app, "the run ends", |app| {
        app.orb_runs(MEETINGS, 1)
            .is_ok_and(|runs| runs[0].status == AiOrbRunStatus::Succeeded)
    });
    // Five more reads, then the answer.
    assert_eq!(provider.answers().len(), 6);
    assert_record(
        &orbs::run_files(&fixture.root)[0].1,
        &[
            ("status", "succeeded"),
            ("step", "56"),
            ("budgets", "2"),
            ("tool_calls", "55"),
        ],
    );
}

//! An Orb that offers to run on a schedule. It can't write its own file,
//! so it suggests the routine and Noura asks you in words, whatever the
//! Orb's mode. Your answer adds that routine and signs for it alone, and
//! until then nothing changes.

use crate::support;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use app_core::{AiOrbState, AiToolDetail, AiToolPrompt, App, approvals::ApprovalScope as Scope};
use serde_json::{Value, json};
use support::{
    FakeSystem, Fixture, ai,
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
};

fn desk(lines: &str, body: &str, provider: Arc<Scripted>) -> (App, Fixture) {
    let mut files = orbs::meetings(&["*"], &[], "2026-11-01T10:00:00Z");
    files[0].1 = orbs::orb_file(MEETINGS, lines, body, "2026-11-01T10:00:00Z");
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let fixture = Fixture::new(&files);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    app.set_ai_client(provider);
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    (app, fixture)
}

/// A model that calls `tool` once and then says it's done.
fn calls(tool: &'static str, arguments: Value) -> Arc<Scripted> {
    Scripted::new(move |request| {
        if orbs::has_result(request) {
            Reply::Text("Done.".to_owned())
        } else {
            Reply::Call(tool.to_owned(), arguments.clone())
        }
    })
}

/// What Noura asks once the Orb got `message`.
fn asked(app: &mut App, message: &str) -> AiToolPrompt {
    app.send_to_orb(MEETINGS, message).unwrap();
    let deadline = Instant::now() + app_core::patience(Duration::from_secs(60));
    loop {
        app.poll();
        if let Some(prompt) = app.ai_tool_prompt() {
            return prompt;
        }
        assert!(Instant::now() < deadline, "nothing asked");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn file(fixture: &Fixture) -> String {
    String::from_utf8(fixture.read(MEETINGS_FILE)).unwrap()
}

fn grants(fixture: &Fixture) -> usize {
    std::fs::read_dir(fixture.root.join(format!(".noura/grants/{MEETINGS}")))
        .map_or(0, Iterator::count)
}

const EVERYTHING: &str = "tools:\n- '*'\nwrites:\n- '*'\ntriggers: []\n";

#[test]
fn a_routine_an_orb_suggests_goes_in_once_you_allow_it_in_words() {
    let task = "List the tasks due today.";
    let provider = calls(
        "suggest_routine",
        json!({ "title": "Morning check", "when": "every day at 8:00", "task": task }),
    );
    // Nothing allows it to add one by itself, Full access included.
    for more in ["approval: ask\n", "approval: auto\n", "full_access: true\n"] {
        let lines = format!("{EVERYTHING}{more}");
        let (mut app, fixture) = desk(&lines, "", provider.clone());
        let before = (file(&fixture), grants(&fixture));

        let prompt = asked(&mut app, "Do this every morning at 8.");
        assert_eq!(
            prompt.heading,
            "Add a routine: Morning check · Every day at 8:00"
        );
        assert_eq!(prompt.scopes, [Scope::Once]);
        assert_eq!(
            prompt.details,
            [AiToolDetail::Field {
                label: "Task".to_owned(),
                value: task.to_owned(),
            }]
        );
        assert_eq!((file(&fixture), grants(&fixture)), before, "{more}");

        app.answer_ai_approval(&prompt, Some(Scope::Once)).unwrap();
        orbs::wait_for_runs(&mut app, MEETINGS, 1);
        let orb = orbs::orb(&app, MEETINGS);
        assert_eq!(orb.triggers, ["schedule 0 8 * * *"], "{more}");
        assert_eq!(orb.state, AiOrbState::Idle, "{more}");
        // Structured named routine written in frontmatter; empty Orb body stays untouched!
        let written = file(&fixture);
        assert!(written.contains("title: Morning check"), "{written}");
        assert!(written.contains("trigger: schedule 0 8 * * *"), "{written}");
        assert!(written.contains("enabled: true"), "{written}");
        assert!(written.contains(task), "{written}");
        assert!(written.ends_with("---\n"), "{written}");
        let caps = app.orb_capabilities(MEETINGS).unwrap();
        assert_eq!(caps.routines.len(), 1);
        assert_eq!(caps.routines[0].title, "Morning check");
        assert_eq!(caps.routines[0].words, "Every day at 8:00");
        assert!(caps.routines[0].enabled);
        assert!(app.orb_review().is_none());

        // What you allowed is that routine. One more from outside waits.
        let wider = written.replace("triggers: []\n", "triggers:\n- schedule 0 * * * *\n");
        assert_ne!(wider, written);
        std::fs::write(fixture.root.join(MEETINGS_FILE), wider).unwrap();
        app.rescan();
        support::settle(&mut app);
        assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Review);
    }
}

#[test]
fn a_routine_you_deny_changes_nothing() {
    let provider = calls(
        "suggest_routine",
        json!({ "when": "every hour", "task": "Look around." }),
    );
    let (mut app, fixture) = desk(EVERYTHING, "Follow up.\n", provider);
    let before = (file(&fixture), grants(&fixture));
    // A time Noura can't read never reaches you.
    app.send_to_orb(MEETINGS, "Keep looking.").unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!((file(&fixture), grants(&fixture)), before);

    let provider = calls("suggest_routine", json!({ "when": "schedule 0 8 * * 1" }));
    let (mut app, fixture) = desk(EVERYTHING, "Follow up.\n", provider);
    let before = (file(&fixture), grants(&fixture));
    let prompt = asked(&mut app, "Every Monday at 8.");
    assert_eq!(prompt.heading, "Add a routine: Every Monday at 8:00");
    app.answer_ai_approval(&prompt, None).unwrap();
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    assert_eq!((file(&fixture), grants(&fixture)), before);
    assert!(orbs::orb(&app, MEETINGS).triggers.is_empty());
}

/// No answer lets the file tools write an Orb's file, so Noura refuses at
/// once instead of asking for a yes it can't keep.
#[test]
fn an_orbs_own_file_is_refused_without_asking() {
    let provider = calls(
        "edit",
        json!({
            "path": MEETINGS_FILE,
            "edits": [{ "oldText": "triggers: []", "newText": "triggers:\n- schedule 0 8 * * *" }]
        }),
    );
    for more in ["approval: ask\n", "full_access: true\n"] {
        let lines = format!("{EVERYTHING}{more}");
        let (mut app, fixture) = desk(&lines, "Follow up.\n", provider.clone());
        let before = (file(&fixture), grants(&fixture));
        app.send_to_orb(MEETINGS, "Run every day at 8.").unwrap();
        let deadline = Instant::now() + app_core::patience(Duration::from_secs(60));
        while orbs::runs(&app, MEETINGS)
            .iter()
            .all(|run| run.status == app_core::AiOrbRunStatus::Running)
        {
            app.poll();
            assert_eq!(app.ai_tool_prompt(), None, "{more}");
            assert!(Instant::now() < deadline, "the run never ended");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!((file(&fixture), grants(&fixture)), before, "{more}");
        assert_eq!(orbs::orb(&app, MEETINGS).state, AiOrbState::Idle);
    }
}

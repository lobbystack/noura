//! Suggested for Orbs Home (ticket 18): the Default Orb writes up to five
//! suggestions once a day through the write tool, Start runs one and
//! removes it, Hide moves its title to `hidden`, outside edits show after
//! reconciliation, and turning Suggestions off stops the daily run and
//! leaves the file.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use app_core::{App, ThreadItem};
use workspace_format::suggestions::{SUGGESTED_PATH, SuggestionsFile};

use crate::support::{
    FakeSystem, Fixture, ai,
    orbs::{Reply, Scripted},
};

pub(super) fn suggestions(titles: &[(&str, &str)]) -> SuggestionsFile {
    SuggestionsFile {
        hidden: Vec::new(),
        items: titles
            .iter()
            .map(|(title, reason)| {
                workspace_format::suggestions::Suggestion::new(title, reason).unwrap()
            })
            .collect(),
    }
}

fn fixture_with(file: &SuggestionsFile) -> Fixture {
    Fixture::new(&[(SUGGESTED_PATH, file.serialize().as_bytes())])
}

fn launch(fixture: &Fixture, provider: Arc<Scripted>, system: Arc<FakeSystem>) -> App {
    let mut app = fixture.app_with(system);
    app.set_ai_client(provider);
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app
}

fn wait_until(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        crate::support::settle(app);
        if done(app) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn read_file(fixture: &Fixture) -> String {
    String::from_utf8(fixture.read(SUGGESTED_PATH)).unwrap_or_default()
}

#[test]
fn daily_run_writes_the_file() {
    let hidden =
        workspace_format::suggestions::Suggestion::new("Summarize the call", "Transcript").unwrap();
    let initial = SuggestionsFile {
        hidden: vec![hidden.title],
        items: Vec::new(),
    };
    let fixture = fixture_with(&initial);
    let system = FakeSystem::new();
    system.set_clock("2026-11-18T14:00:00Z", "America/Toronto");
    let provider = Scripted::new(|_| {
        Reply::Text(
            serde_json::json!([
                {"title": "Draft the launch email", "reason": "Due Thursday"},
                {"title": "Summarize the call", "reason": "Transcript from Friday"},
                {"title": "Water the plants", "reason": "No rain this week"},
                {"title": "Review notes", "reason": "New notes"},
                {"title": "Plan the week", "reason": "Sunday evening"},
                {"title": "Call the dentist", "reason": "Follow-up"},
                {"title": "Extra sixth", "reason": "Past five"}
            ])
            .to_string(),
        )
    });
    let mut app = launch(&fixture, provider.clone(), system.clone());

    app.check_suggestions();
    wait_until(&mut app, "Suggested.md holds five suggestions", |app| {
        app.ai_suggestions().len() == 5
    });
    let file = read_file(&fixture);
    let parsed = SuggestionsFile::parse(&file).unwrap();
    assert_eq!(parsed.hidden, ["Summarize the call"]);
    let titles: Vec<&str> = parsed
        .items
        .iter()
        .map(|item| item.title.as_str())
        .collect();
    assert_eq!(
        titles,
        [
            "Draft the launch email",
            "Water the plants",
            "Review notes",
            "Plan the week",
            "Call the dentist",
        ]
    );
    assert_eq!(parsed.serialize(), file, "the file is canonical");
    assert_eq!(provider.requests().len(), 1);
    let last = fixture.app_data.path().join("ai/suggestions.json");
    wait_until(&mut app, "the day is recorded", |_| last.exists());

    // The same day, Orbs Home doesn't ask again.
    app.check_suggestions();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(provider.requests().len(), 1);
    assert_eq!(read_file(&fixture), file);

    // The next day it writes again.
    system.advance(Duration::from_secs(24 * 60 * 60));
    app.check_suggestions();
    wait_until(&mut app, "the next day asks again", |_| {
        provider.requests().len() == 2
    });
    wait_until(&mut app, "the daily run finished", |_| last.exists());
    assert_eq!(
        SuggestionsFile::parse(&read_file(&fixture))
            .unwrap()
            .items
            .len(),
        5
    );
}

#[test]
fn malformed_file_shows_diagnostic_and_is_not_rewritten() {
    let fixture = Fixture::new(&[(SUGGESTED_PATH, b"not a suggestions file\n")]);
    let system = FakeSystem::new();
    let provider = Scripted::new(|_| Reply::Text("[]".to_owned()));
    let mut app = launch(&fixture, provider.clone(), system);
    assert!(app.ai_suggestions().is_empty());
    let home = app.orbs_home().unwrap();
    assert!(home.suggested.is_empty());
    assert!(
        home.suggestion_problem.is_some(),
        "{:?}",
        home.suggestion_problem
    );
    app.check_suggestions();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        provider.requests().len(),
        0,
        "no daily run over a malformed file"
    );
    assert_eq!(read_file(&fixture), "not a suggestions file\n");
}

#[test]
fn start_and_hide() {
    let initial = suggestions(&[
        ("Draft the launch email", "Due Thursday"),
        ("Summarize the call", "Transcript from Friday"),
    ]);
    let fixture = fixture_with(&initial);
    let provider = Scripted::new(|_| Reply::Text("Done.".to_owned()));
    let mut app = launch(&fixture, provider, FakeSystem::new());

    let run = app.start_ai_suggestion("Draft the launch email").unwrap();
    crate::support::plugins::wait_until(&mut app, "the run ends", |app| {
        app.read_run_view(&run.id).is_ok_and(|view| !view.can_stop)
    });
    let view = app.read_run_view(&run.id).unwrap();
    assert!(
        view.thread.iter().any(|item| matches!(
            item,
            ThreadItem::Message(message)
                if message.author == app_core::RunAuthor::You
                    && message.text == "Draft the launch email\n\nDue Thursday"
        )),
        "{:?}",
        view.thread
    );
    let file = SuggestionsFile::parse(&read_file(&fixture)).unwrap();
    assert_eq!(
        file.items
            .iter()
            .map(|item| item.title.as_str())
            .collect::<Vec<_>>(),
        ["Summarize the call"]
    );
    assert!(file.hidden.is_empty());

    app.hide_ai_suggestion("Summarize the call").unwrap();
    let file = SuggestionsFile::parse(&read_file(&fixture)).unwrap();
    assert!(file.items.is_empty());
    assert_eq!(file.hidden, ["Summarize the call"]);
    assert!(app.ai_suggestions().is_empty());
    assert!(app.hide_ai_suggestion("Summarize the call").is_err());
}

#[test]
fn outside_edits_show() {
    let initial = suggestions(&[("Draft the launch email", "Due Thursday")]);
    let fixture = fixture_with(&initial);
    let provider = Scripted::new(|_| Reply::Text("Done.".to_owned()));
    let mut app = launch(&fixture, provider, FakeSystem::new());
    let home = app.orbs_home().unwrap();
    assert_eq!(home.suggested.len(), 1);
    assert_eq!(home.suggested[0].title, "Draft the launch email");

    let edited = suggestions(&[
        ("Summarize the call", "Transcript from Friday"),
        ("Water the plants", "No rain this week"),
    ]);
    std::fs::write(fixture.root.join(SUGGESTED_PATH), edited.serialize()).unwrap();
    app.rescan();
    wait_until(&mut app, "the outside edit shows on Home", |app| {
        let titles: Vec<String> = app
            .orbs_home()
            .unwrap()
            .suggested
            .into_iter()
            .map(|item| item.title)
            .collect();
        titles == ["Summarize the call", "Water the plants"]
    });
}

#[test]
fn the_switch_stops_the_run() {
    let initial = suggestions(&[("Draft the launch email", "Due Thursday")]);
    let fixture = fixture_with(&initial);
    let system = FakeSystem::new();
    system.set_clock("2026-11-18T14:00:00Z", "America/Toronto");
    let provider =
        Scripted::new(|_| Reply::Text(r#"[{"title":"Other","reason":"Reason"}]"#.to_owned()));
    let mut app = launch(&fixture, provider.clone(), system);
    assert!(app.ai_suggestions_on());
    app.set_ai_suggestions(false).unwrap();
    assert!(!app.ai_suggestions_on());
    let home = app.orbs_home().unwrap();
    assert!(home.suggested.is_empty(), "the section hides");
    app.check_suggestions();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(provider.requests().len(), 0, "no daily run while off");
    assert_eq!(read_file(&fixture), initial.serialize(), "the file stays");
}

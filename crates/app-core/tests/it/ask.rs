//! Questions (ticket 04): `ask` ends its run `waiting` with
//! `limit: question`. The question waits in Waiting for you, the
//! Inbox's section, and your answer joins the run's chat and continues
//! the same run, also after a restart. While it waits, a message to the
//! Orb's thread answers it.

use crate::support;
use std::sync::Arc;

use app_core::{AiOrbRunStatus, App};
use serde_json::json;

use support::{
    FakeSystem, Fixture,
    ai::{self, Request},
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
    plugins,
};

fn fixture() -> Fixture {
    let file = orbs::orb_file(
        MEETINGS,
        "tools:\n- '*'\nwrites:\n- '*'\n",
        "You book trips.\n",
        "2026-11-01T10:00:00Z",
    );
    Fixture::new(&[(MEETINGS_FILE, &file)])
}

fn launch(fixture: &Fixture, provider: Arc<Scripted>) -> App {
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    app.set_ai_client(provider);
    if app.ai_providers().is_empty() {
        app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
            .unwrap();
    }
    app
}

/// Whether your last message in `request` is `text`.
fn answered(request: &Request, text: &str) -> bool {
    request
        .messages
        .iter()
        .rev()
        .find(|line| line.starts_with("user: "))
        .is_some_and(|line| line == &format!("user: {text}"))
}

/// A provider that asks which month, then books the month you answer.
fn asking() -> Arc<Scripted> {
    Scripted::new(|request| {
        for month in ["May", "June"] {
            if answered(request, month) {
                return Reply::Text(format!("Booked {month}."));
            }
        }
        Reply::Call(
            "ask".to_owned(),
            json!({ "question": "Which month?", "choices": ["May", "June"] }),
        )
    })
}

fn record(fixture: &Fixture) -> String {
    let records = orbs::run_files(&fixture.root);
    assert_eq!(records.len(), 1, "{records:?}");
    records[0].1.clone()
}

#[test]
fn an_answer_continues_the_run() {
    let fixture = fixture();
    let provider = asking();
    let mut app = launch(&fixture, provider.clone());
    app.send_to_orb(MEETINGS, "Book the trip.").unwrap();
    plugins::wait_until(&mut app, "the question waits", |app| {
        !app.ai_waiting_questions().is_empty()
    });
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    let question = app.ai_waiting_questions().remove(0);
    assert_eq!(question.question, "Which month?");
    assert_eq!(question.choices, ["May", "June"]);
    assert_eq!(question.orb, "Meetings");
    let text = record(&fixture);
    assert_eq!(ai::frontmatter(&text, "status").as_deref(), Some("waiting"));
    assert_eq!(ai::frontmatter(&text, "limit").as_deref(), Some("question"));
    // The Inbox shows it in Waiting for you.
    let inbox = app.inbox(&app.plugin_frame());
    assert_eq!(inbox.waiting.len(), 1);
    assert_eq!(inbox.waiting[0].run_id(), Some(question.run.as_str()));
    let detail = app.waiting_detail(&inbox.waiting[0]);
    assert!(detail.starts_with("Meetings · "), "{detail}");

    // After a restart, the question still waits, and the answer continues
    // the same run.
    app.close_window();
    drop(app);
    let mut app = launch(&fixture, provider.clone());
    plugins::wait_until(&mut app, "the question waits again", |app| {
        !app.ai_waiting_questions().is_empty()
    });
    assert_eq!(app.ai_waiting_questions()[0].run, question.run);
    app.answer_ai_question(&question.run, "June").unwrap();
    plugins::wait_until(&mut app, "the run ends", |app| {
        app.orb_runs(MEETINGS, 10).is_ok_and(|runs| {
            runs.iter()
                .any(|run| run.status == AiOrbRunStatus::Succeeded)
        })
    });
    let runs = orbs::runs(&app, MEETINGS);
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].id, question.run);
    assert!(app.ai_waiting_questions().is_empty());
    let last = provider.orb_requests().pop().unwrap();
    let asked = last
        .messages
        .iter()
        .position(|line| line.contains("{\"asked\":true}"))
        .expect("the question's result");
    assert_eq!(last.messages[asked + 1], "user: June");
    let text = record(&fixture);
    assert_eq!(
        ai::frontmatter(&text, "status").as_deref(),
        Some("succeeded")
    );
    // Answering again changes nothing.
    assert!(app.answer_ai_question(&question.run, "May").is_err());
}

#[test]
fn a_message_to_the_thread_answers_the_question() {
    let fixture = fixture();
    let provider = asking();
    let mut app = launch(&fixture, provider.clone());
    app.send_to_orb(MEETINGS, "Book the trip.").unwrap();
    plugins::wait_until(&mut app, "the question waits", |app| {
        !app.ai_waiting_questions().is_empty()
    });
    orbs::wait_for_runs(&mut app, MEETINGS, 1);
    app.send_to_orb(MEETINGS, "May").unwrap();
    plugins::wait_until(&mut app, "the run ends", |app| {
        app.orb_runs(MEETINGS, 10).is_ok_and(|runs| {
            runs.iter()
                .any(|run| run.status == AiOrbRunStatus::Succeeded)
        })
    });
    assert_eq!(orbs::runs(&app, MEETINGS).len(), 1);
    assert!(app.ai_waiting_questions().is_empty());
}

#[test]
fn a_plain_chat_shows_the_question_and_a_choice_answers_it() {
    use app_core::{WaitingAction, WaitingKind};
    let fixture = Fixture::new(&[]);
    let provider = asking();
    let mut app = launch(&fixture, provider.clone());
    let Some(folder) = ai::folder() else {
        return;
    };
    plugins::install_and_enable(&mut app, folder.path(), "chat");
    plugins::wait_until(&mut app, "the AI page shows", |app| {
        app.plugin_frame().page(ai::PAGE).cloned().is_some()
    });
    let provider_id = app.ai_providers()[0].id.clone();
    ai::send(&mut app, "Book the trip.", &provider_id);
    ai::wait_until(&mut app, "the choices show", |app| {
        app.waiting().iter().any(|item| {
            matches!(
                &item.kind,
                WaitingKind::Question { text, choices }
                    if text == "Which month?" && choices == &["May", "June"]
            )
        })
    });
    assert_eq!(app.ai_waiting_questions().len(), 1);
    assert!(
        !ai::lines(&app)
            .iter()
            .any(|line| line.contains("turned off a plugin")),
        "{:?}",
        ai::lines(&app)
    );
    let item = app
        .waiting()
        .into_iter()
        .find(|item| matches!(item.kind, WaitingKind::Question { .. }))
        .expect("waiting question item");
    assert!(
        item.actions()
            .contains(&WaitingAction::Choose("June".to_owned()))
    );
    app.act_on_waiting(&item, &WaitingAction::Choose("June".to_owned()))
        .unwrap();
    ai::wait_until(&mut app, "the answer comes", |app| {
        ai::lines(app).contains(&"md: Booked June.".to_owned())
    });
    assert!(app.ai_waiting_questions().is_empty());
    assert!(app.waiting().is_empty());
    // One run asked and answered.
    let requests = provider.requests();
    assert!(requests.iter().all(|request| !orbs::is_orb(request)));
    let records = std::fs::read_dir(fixture.root.join("Chats"))
        .unwrap()
        .flatten()
        .flat_map(|chat| {
            std::fs::read_dir(chat.path().join("Runs"))
                .into_iter()
                .flatten()
        })
        .flatten()
        .flat_map(|day| std::fs::read_dir(day.path()).into_iter().flatten())
        .flatten()
        // Not the file that a write puts beside a record for a moment.
        .filter(|file| file.path().extension().is_some_and(|kind| kind == "md"))
        .count();
    assert_eq!(records, 1);
}

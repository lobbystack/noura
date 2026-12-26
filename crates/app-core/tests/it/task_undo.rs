//! Seam 1: undoing a task you checked off. A notice offers Undo, which puts
//! back what the check changed and leaves what someone else changed since;
//! ⌘Z does the same while the task's page shows.

use crate::support;
use app_core::{App, OpenAs, PluginCheck, PluginEvent};
use support::{
    FakeSystem, Fixture,
    tasks::{self, A, B, labels, property, rows, send, task_file, with_tasks},
};

const VET: &str = "tasks/Call the vet.md";

/// Two tasks due today, one of them started.
fn workspace() -> Fixture {
    Fixture::new(&[
        (
            VET,
            &task_file(
                A,
                "status: in-progress\npriority: low\ndue: 2026-10-21\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
        (
            "tasks/Pay rent.md",
            &task_file(
                B,
                "status: todo\npriority: urgent\ndue: 2026-10-21\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
    ])
}

fn app_on(fixture: &Fixture) -> App {
    let system = FakeSystem::new();
    system.set_clock("2026-10-21T15:00:00Z", "America/Toronto");
    fixture.app_with(system)
}

/// Check or clear the box of the task `label` in the page's list.
fn check(app: &mut App, label: &str, checked: bool) {
    let row = rows(app)
        .into_iter()
        .find(|row| row.label == label)
        .unwrap_or_else(|| panic!("{label} is listed"));
    let check = PluginCheck {
        node: "tasks-today".to_owned(),
        item: row.id,
        checked,
    };
    send(app, PluginEvent::Checked(check));
}

fn status(fixture: &Fixture, path: &str) -> Option<serde_json::Value> {
    property(&fixture.read(path), "status")
}

/// Wait until the page lists `tasks`, once its plugin read the files again.
fn lists(app: &mut App, tasks: &[&str]) {
    support::plugins::wait_until(app, "the page lists the tasks again", |app| {
        labels(app) == tasks
    });
}

fn title(app: &App) -> Option<String> {
    app.notice().map(|notice| notice.title.clone())
}

#[test]
fn undo_puts_a_checked_task_back_as_it_was() {
    let fixture = workspace();
    let mut app = app_on(&fixture);
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    app.open_page(tasks::PAGE, OpenAs::Preview);
    support::settle(&mut app);
    assert!(!app.can_undo_tick());

    check(&mut app, "Call the vet", true);
    assert_eq!(status(&fixture, VET), Some("done".into()));
    assert_eq!(labels(&app), ["Pay rent"]);
    assert_eq!(
        title(&app).as_deref(),
        Some("Checked off \u{201c}Call the vet\u{201d}")
    );
    assert!(app.notice_undoes());
    assert!(app.can_undo_tick());

    // It was in progress, and is again.
    app.undo_tick();
    support::settle(&mut app);
    assert_eq!(status(&fixture, VET), Some("in-progress".into()));
    lists(&mut app, &["Pay rent", "Call the vet"]);
    assert_eq!(title(&app), None);
    assert!(!app.can_undo_tick());
}

#[test]
fn each_undo_takes_back_the_check_before_it() {
    let fixture = workspace();
    let mut app = app_on(&fixture);
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    app.open_page(tasks::PAGE, OpenAs::Preview);
    support::settle(&mut app);
    check(&mut app, "Pay rent", true);
    check(&mut app, "Call the vet", true);

    app.undo_tick();
    support::settle(&mut app);
    lists(&mut app, &["Call the vet"]);
    app.undo_tick();
    support::settle(&mut app);
    lists(&mut app, &["Pay rent", "Call the vet"]);
    assert!(!app.can_undo_tick());
}

#[test]
fn undo_keeps_what_someone_changed_since() {
    let fixture = workspace();
    let mut app = app_on(&fixture);
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    app.open_page(tasks::PAGE, OpenAs::Preview);
    support::settle(&mut app);
    let path = fixture.root.join(VET);
    check(&mut app, "Call the vet", true);
    let done = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, done.replace("priority: low", "priority: high")).unwrap();

    app.undo_tick();
    support::settle(&mut app);
    assert_eq!(status(&fixture, VET), Some("in-progress".into()));
    assert_eq!(
        property(&fixture.read(VET), "priority"),
        Some("high".into())
    );
    lists(&mut app, &["Pay rent", "Call the vet"]);

    // Someone cancelled it after you checked it off, so it stays as is.
    check(&mut app, "Call the vet", true);
    let done = std::fs::read_to_string(&path).unwrap();
    let cancelled = done.replace("status: done", "status: cancelled");
    std::fs::write(&path, &cancelled).unwrap();
    app.undo_tick();
    support::settle(&mut app);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), cancelled);
    assert_eq!(title(&app).as_deref(), Some("Couldn't undo it"));
    assert!(!app.notice_undoes());
}

#[test]
fn only_the_page_you_checked_it_on_undoes_from_the_keyboard() {
    let fixture = workspace();
    let mut app = app_on(&fixture);
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    app.open_page(tasks::PAGE, OpenAs::Preview);
    support::settle(&mut app);
    tasks::choose(&mut app, "views", "view:all");
    check(&mut app, "Pay rent", true);
    assert!(app.can_undo_tick());

    app.open_page(app_core::FILES_PAGE, OpenAs::Preview);
    support::settle(&mut app);
    assert!(!app.can_undo_tick());
    assert!(app.notice_undoes());

    // Clearing the box takes the check back itself.
    app.open_page(tasks::PAGE, OpenAs::Preview);
    support::settle(&mut app);
    check(&mut app, "Pay rent", false);
    assert!(!app.can_undo_tick());
    assert!(!app.notice_undoes());
}

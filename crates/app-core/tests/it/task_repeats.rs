//! Seam 1: repeating tasks. Marking one done, from its row, its details,
//! its menu, the Inbox, a board or a tool, moves it to its next date once,
//! however many times or places the same date is checked. A notice says
//! where it went and one Undo puts everything back, unless someone changed
//! it since.

use crate::support;
use app_core::{
    AgentWorkspace, App, InputValue, OpenAs, PluginCheck, PluginEvent, PluginMove, PluginPlace,
};
use serde_json::{Value, json};
use support::{
    FakeSystem, Fixture,
    plugins::{self, PluginFolder},
    projects,
    tasks::{
        self, A, B, H, PAGE, due_rows, labels, pane_change, pane_input, property, rows,
        select_in_pane, send, send_due, task_file, with_tasks,
    },
};

const WATER: &str = "tasks/Water the plants.md";

/// Monday, December 21 2026, in Toronto.
const NOW: &str = "2026-12-21T15:00:00Z";

/// A task due today with two subtasks, one done, that repeats as `more`
/// says.
fn water(more: &str) -> Vec<u8> {
    format!(
        "---\nid: task_{A}\ntype: task\nstatus: in-progress\npriority: low\ndue: 2026-12-21\n\
         {more}created: 2026-10-01T10:00:00Z\nupdated: 2026-10-01T10:00:00Z\n---\n\
         Not the cactus.\n\n- [x] Kitchen\n- [ ] Hall\n"
    )
    .into_bytes()
}

const WEEKLY: &str = "repeat: FREQ=WEEKLY;BYDAY=MO\n";

fn fixture(more: &str) -> Fixture {
    Fixture::new(&[(WATER, &water(more))])
}

fn app_on(fixture: &Fixture) -> App {
    let system = FakeSystem::new();
    system.set_clock(NOW, "America/Toronto");
    fixture.app_with(system)
}

/// The app with the Tasks page open on Today.
fn opened(fixture: &Fixture) -> Option<(App, PluginFolder)> {
    let mut app = app_on(fixture);
    let folder = with_tasks(&mut app)?;
    app.open_page(PAGE, OpenAs::Preview);
    support::settle(&mut app);
    Some((app, folder))
}

fn held(fixture: &Fixture, key: &str) -> Option<Value> {
    property(&fixture.read(WATER), key)
}

/// The dates the file says are done or skipped, each as `2026-12-21 done`.
fn log(fixture: &Fixture) -> Vec<String> {
    held(fixture, "repeat_log")
        .and_then(|lines| lines.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|line| {
            line.as_str()
                .unwrap()
                .rsplit_once(' ')
                .unwrap()
                .0
                .to_owned()
        })
        .collect()
}

/// The row of the watering task as the page shows it.
fn row(app: &App) -> String {
    rows(app)
        .into_iter()
        .find(|row| row.label == "Water the plants")
        .expect("the task is listed")
        .id
}

fn checked(list: &str, row: &str, checked: bool) -> PluginEvent {
    PluginEvent::Checked(PluginCheck {
        node: list.to_owned(),
        item: row.to_owned(),
        checked,
    })
}

fn title(app: &App) -> Option<String> {
    app.notice().map(|notice| notice.title.clone())
}

#[test]
fn done_moves_it_to_its_next_date_and_one_undo_puts_everything_back() {
    let fixture = fixture("repeat: FREQ=WEEKLY;BYDAY=MO;COUNT=5\n");
    let Some((mut app, _folder)) = opened(&fixture) else {
        return;
    };
    let before = fixture.read(WATER);
    let row = row(&app);
    send(&mut app, checked("tasks-today", &row, true));

    assert_eq!(held(&fixture, "due"), Some("2026-12-28".into()));
    assert_eq!(held(&fixture, "status"), Some("todo".into()));
    assert_eq!(
        held(&fixture, "repeat"),
        Some("FREQ=WEEKLY;BYDAY=MO;COUNT=4".into())
    );
    assert_eq!(log(&fixture), ["2026-12-21 done"]);
    let text = String::from_utf8(fixture.read(WATER)).unwrap();
    assert!(
        text.ends_with("Not the cactus.\n\n- [ ] Kitchen\n- [ ] Hall\n"),
        "{text}"
    );
    assert_eq!(title(&app).as_deref(), Some("Done. Next: Mon, Dec 28"));
    assert!(app.can_undo());
    assert!(app.notice_undoes());

    app.undo();
    support::settle(&mut app);
    let after = fixture.read(WATER);
    for key in ["due", "status", "repeat", "repeat_log"] {
        assert_eq!(property(&after, key), property(&before, key), "{key}");
    }
    let text = String::from_utf8(after).unwrap();
    assert!(text.ends_with("- [x] Kitchen\n- [ ] Hall\n"), "{text}");
    assert!(!app.can_undo());
    assert_eq!(title(&app), None);
}

#[test]
fn undo_keeps_what_another_app_changed_and_never_overwrites_a_newer_date() {
    let fixture = fixture(WEEKLY);
    let Some((mut app, _folder)) = opened(&fixture) else {
        return;
    };
    let path = fixture.root.join(WATER);
    let change = |from: &str, to: &str| {
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "{text}");
        std::fs::write(&path, text.replace(from, to)).unwrap();
    };
    let first = row(&app);
    send(&mut app, checked("tasks-today", &first, true));
    change("priority: low", "priority: high");
    app.undo();
    support::settle(&mut app);
    assert_eq!(held(&fixture, "due"), Some("2026-12-21".into()));
    assert_eq!(held(&fixture, "priority"), Some("high".into()));

    plugins::wait_until(&mut app, "the task is due today again", |app| {
        labels(app) == ["Water the plants"]
    });
    let first = row(&app);
    send(&mut app, checked("tasks-today", &first, true));
    change("due: 2026-12-28", "due: 2026-12-30");
    let moved = fixture.read(WATER);
    app.undo();
    support::settle(&mut app);
    assert_eq!(fixture.read(WATER), moved);
    assert_eq!(title(&app).as_deref(), Some("Couldn't undo it"));
}

/// As with a double click: both checks name the date the page showed.
#[test]
fn one_date_checked_twice_moves_the_task_once() {
    let fixture = fixture(WEEKLY);
    let Some((mut app, _folder)) = opened(&fixture) else {
        return;
    };
    tasks::choose(&mut app, "views", "view:all");
    let place = PluginPlace::Page(PAGE.to_owned());
    let check = checked("tasks-all", &row(&app), true);
    app.send_plugin_event(&place, &check);
    app.send_plugin_event(&place, &check);
    support::settle(&mut app);
    // A click that comes after the page moved on still names that date.
    send(&mut app, check);
    assert_eq!(held(&fixture, "due"), Some("2026-12-28".into()));
    assert_eq!(log(&fixture), ["2026-12-21 done"]);
    assert_eq!(tasks::text(&app, "notice"), None);

    // The next date is another matter.
    let next = checked("tasks-all", &row(&app), true);
    send(&mut app, next);
    assert_eq!(held(&fixture, "due"), Some("2027-01-04".into()));
    assert_eq!(title(&app).as_deref(), Some("Done. Next: Mon, Jan 4, 2027"));

    // Each undo goes back one date.
    app.undo();
    support::settle(&mut app);
    assert_eq!(held(&fixture, "due"), Some("2026-12-28".into()));
    app.undo();
    support::settle(&mut app);
    assert_eq!(held(&fixture, "due"), Some("2026-12-21".into()));
}

#[test]
fn two_windows_that_show_one_date_move_the_task_once() {
    let fixture = fixture(WEEKLY);
    let Some((mut first, _folder)) = opened(&fixture) else {
        return;
    };
    let mut second = first.new_window().expect("a second window opens");
    second.open_page(PAGE, OpenAs::Preview);
    support::settle(&mut second);
    let place = PluginPlace::Page(PAGE.to_owned());
    let check = checked("tasks-today", &row(&second), true);
    first.send_plugin_event(&place, &check);
    second.send_plugin_event(&place, &check);
    support::settle(&mut first);
    support::settle(&mut second);
    assert_eq!(held(&fixture, "due"), Some("2026-12-28".into()));
    assert_eq!(log(&fixture), ["2026-12-21 done"]);
    // Only the window that did it offers to undo it.
    assert!(first.can_undo());
    assert!(!second.can_undo());
    assert_eq!(title(&second), None);
}

/// The JSON a tool of Tasks answered with, or the code it refused with.
fn tool(agent: &AgentWorkspace, name: &str, arguments: &Value) -> Result<Value, String> {
    match agent.call_plugin_tool("tasks", name, &arguments.to_string()) {
        Ok(answer) => Ok(serde_json::from_str(&answer).unwrap()),
        Err(error) => {
            let refusal: Value = serde_json::from_str(&error.message)
                .unwrap_or_else(|_| panic!("{}: {}", error.code, error.message));
            Err(refusal["code"].as_str().unwrap().to_owned())
        }
    }
}

/// `noura-mcp` runs beside the app, in a process of its own.
#[test]
fn the_app_and_noura_mcp_move_one_date_once() {
    let fixture = fixture(WEEKLY);
    let Some((mut app, _folder)) = opened(&fixture) else {
        return;
    };
    let system = FakeSystem::new();
    system.set_clock(NOW, "America/Toronto");
    let agent = AgentWorkspace::open_with(fixture.app_data.path(), &fixture.root, system).unwrap();
    let listed = tool(&agent, "list", &json!({})).unwrap();
    let revision = &listed["tasks"][0]["revision"];
    let complete = json!({ "id": format!("task_{A}"), "expected_revision": revision });
    // The page still shows the date when the tool answers.
    let stale = checked("tasks-today", &row(&app), true);
    let done = tool(&agent, "complete", &complete).unwrap();
    assert_eq!(done["properties"]["due"], "2026-12-28", "{done}");
    assert_eq!(done["properties"]["status"], "todo");
    send(&mut app, stale);
    assert_eq!(held(&fixture, "due"), Some("2026-12-28".into()));
    assert_eq!(log(&fixture), ["2026-12-21 done"]);
    assert_eq!(title(&app), None);

    // The same call again, as after a lost answer.
    assert_eq!(
        tool(&agent, "complete", &complete),
        Err("revision_conflict".into())
    );
    assert_eq!(log(&fixture), ["2026-12-21 done"]);

    // And the other way around: the app was first.
    let read = tool(&agent, "list", &json!({})).unwrap();
    let revision = &read["tasks"][0]["revision"];
    tasks::choose(&mut app, "views", "view:all");
    plugins::wait_until(&mut app, "the page shows the next date", |app| {
        row(app).ends_with("@2026-12-28")
    });
    let check = checked("tasks-all", &row(&app), true);
    send(&mut app, check);
    let complete = json!({ "id": format!("task_{A}"), "expected_revision": revision });
    assert_eq!(
        tool(&agent, "complete", &complete),
        Err("revision_conflict".into())
    );
    assert_eq!(log(&fixture), ["2026-12-21 done", "2026-12-28 done"]);
}

#[test]
fn a_tool_sets_how_a_task_repeats_and_hears_what_is_wrong() {
    let fixture = Fixture::new(&[(
        WATER,
        &task_file(A, "status: todo\n", "2026-10-01T10:00:00Z"),
    )]);
    let Some((_app, _folder)) = opened(&fixture) else {
        return;
    };
    let system = FakeSystem::new();
    system.set_clock(NOW, "America/Toronto");
    let agent = AgentWorkspace::open_with(fixture.app_data.path(), &fixture.root, system).unwrap();
    let update = |properties: Value| {
        let listed = tool(&agent, "list", &json!({})).unwrap();
        let arguments = json!({
            "id": format!("task_{A}"),
            "expected_revision": listed["tasks"][0]["revision"],
            "properties": properties,
        });
        tool(&agent, "update", &arguments)
    };
    let before = fixture.read(WATER);
    // A rule needs a date to start from, and one Noura can follow.
    for refused in [
        json!({"repeat": "FREQ=DAILY"}),
        json!({"repeat": "every blue moon", "due": "2026-12-21"}),
    ] {
        assert_eq!(update(refused), Err("invalid_property".into()));
        assert_eq!(fixture.read(WATER), before);
    }
    let answer = update(json!({"repeat": "FREQ=DAILY", "due": "2026-12-21T09:00:00-05:00"}));
    let properties = &answer.unwrap()["properties"];
    assert_eq!(properties["repeat"], "FREQ=DAILY");
    assert_eq!(properties["time_zone"], "America/Toronto");
    // Its other changes go in with the move to the next date.
    let answer = update(json!({"status": "done", "priority": "high"})).unwrap();
    let properties = &answer["properties"];
    assert_eq!(properties["due"], "2026-12-22T09:00:00-05:00");
    assert_eq!(properties["priority"], "high");
    assert_eq!(properties["status"], "todo");
}

#[test]
fn the_last_date_reads_as_checked_off_and_clearing_the_box_opens_it_again() {
    let fixture = fixture("repeat: FREQ=WEEKLY;BYDAY=MO;COUNT=1\n");
    let Some((mut app, _folder)) = opened(&fixture) else {
        return;
    };
    tasks::choose(&mut app, "views", "view:all");
    let check = checked("tasks-all", &row(&app), true);
    send(&mut app, check);
    assert_eq!(held(&fixture, "status"), Some("done".into()));
    assert_eq!(held(&fixture, "due"), Some("2026-12-21".into()));
    assert_eq!(
        title(&app).as_deref(),
        Some("Checked off \u{201c}Water the plants\u{201d}")
    );
    let clear = checked("tasks-completed", &row(&app), false);
    send(&mut app, clear);
    assert_eq!(held(&fixture, "status"), Some("todo".into()));
    assert_eq!(log(&fixture), Vec::<String>::new());
    // Clearing it took the check back, so nothing is left to undo.
    assert!(!app.can_undo());
    assert_eq!(title(&app), None);
}

#[test]
fn skip_passes_over_the_date_and_undoes_as_well() {
    let fixture = fixture(WEEKLY);
    let Some((mut app, _folder)) = opened(&fixture) else {
        return;
    };
    let skip = PluginEvent::Chosen(format!("skip:{}", row(&app)));
    send(&mut app, skip.clone());
    send(&mut app, skip);
    assert_eq!(held(&fixture, "due"), Some("2026-12-28".into()));
    assert_eq!(log(&fixture), ["2026-12-21 skipped"]);
    assert_eq!(title(&app).as_deref(), Some("Skipped. Next: Mon, Dec 28"));
    app.undo();
    support::settle(&mut app);
    assert_eq!(held(&fixture, "due"), Some("2026-12-21".into()));
    assert_eq!(held(&fixture, "repeat_log"), None);
}

#[test]
fn the_notice_speaks_the_apps_language() {
    let fixture = fixture(WEEKLY);
    let Some((mut app, _folder)) = opened(&fixture) else {
        return;
    };
    app.set_language(app_core::LanguageChoice::Fr);
    support::settle(&mut app);
    let check = checked("tasks-today", &row(&app), true);
    send(&mut app, check);
    let title = title(&app).unwrap();
    assert_eq!(
        app.lang().message(&title),
        "Terminé. Prochaine date\u{a0}: lun. 28 déc."
    );
}

#[test]
fn the_inbox_moves_it_on_and_its_undo_works_there() {
    let fixture = fixture(WEEKLY);
    let Some((mut app, _folder)) = opened(&fixture) else {
        return;
    };
    app.open_page(app_core::FILES_PAGE, OpenAs::Preview);
    support::settle(&mut app);
    let check = checked("due", &due_rows(&app)[0].id, true);
    send_due(&mut app, check);
    assert_eq!(held(&fixture, "due"), Some("2026-12-28".into()));
    assert!(due_rows(&app).is_empty());
    assert_eq!(title(&app).as_deref(), Some("Done. Next: Mon, Dec 28"));
    assert!(app.can_undo());
    app.undo();
    support::settle(&mut app);
    assert_eq!(held(&fixture, "due"), Some("2026-12-21".into()));
}

fn pick(app: &mut App, field: &str, choice: &str) {
    pane_change(app, field, InputValue::Choice(Some(choice.to_owned())));
}

#[test]
fn its_details_choose_how_it_repeats_and_its_status_moves_it_on() {
    let fixture = fixture("");
    let Some((mut app, _folder)) = opened(&fixture) else {
        return;
    };
    select_in_pane(&mut app, &format!("task_{A}"));
    let (chosen, options) = pane_input(&app, "repeat").expect("a task with a date can repeat");
    assert_eq!(chosen, InputValue::Choice(None));
    assert_eq!(options.last().unwrap().label, "Custom");
    pick(&mut app, "repeat", "custom");
    assert_eq!(
        held(&fixture, "repeat"),
        Some("FREQ=WEEKLY;BYDAY=MO".into())
    );
    pick(&mut app, "repeat-interval", "2");
    assert_eq!(
        held(&fixture, "repeat"),
        Some("FREQ=WEEKLY;BYDAY=MO;INTERVAL=2".into())
    );
    pick(&mut app, "status", "done");
    assert_eq!(held(&fixture, "due"), Some("2027-01-04".into()));
    assert_eq!(held(&fixture, "status"), Some("todo".into()));
    assert!(app.can_undo());

    // Moving the date by hand keeps the rule, and Never takes it away but
    // keeps the past.
    pane_change(
        &mut app,
        "due",
        InputValue::Date(Some("2027-01-05".to_owned())),
    );
    assert_eq!(held(&fixture, "due"), Some("2027-01-05".into()));
    assert!(held(&fixture, "repeat").is_some());
    pick(&mut app, "repeat", "never");
    assert_eq!(held(&fixture, "repeat"), None);
    assert_eq!(log(&fixture), ["2026-12-21 done"]);
}

#[test]
fn a_task_without_a_date_offers_no_repeat() {
    let fixture = Fixture::new(&[(
        WATER,
        &task_file(A, "status: todo\n", "2026-10-01T10:00:00Z"),
    )]);
    let Some((mut app, _folder)) = opened(&fixture) else {
        return;
    };
    select_in_pane(&mut app, &format!("task_{A}"));
    assert!(pane_input(&app, "status").is_some());
    assert!(pane_input(&app, "repeat").is_none());
}

#[test]
fn a_boards_done_column_moves_it_on_once_and_offers_undo() {
    let fixture = Fixture::new(&[
        (
            "projects/Garden/Garden.md",
            &projects::project_file(H, "status: active\n", ""),
        ),
        (
            WATER,
            &water(&format!(
                "{WEEKLY}kanban_order: a1\nproject: '[[Garden]]'\n"
            )),
        ),
        (
            "tasks/Plant.md",
            &task_file(
                B,
                "status: done\nkanban_order: a5\nproject: '[[Garden]]'\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
    ]);
    let mut app = app_on(&fixture);
    let (Some(_tasks), Some(_projects)) = (with_tasks(&mut app), projects::with_projects(&mut app))
    else {
        return;
    };
    app.open_page(projects::PAGE, OpenAs::Preview);
    projects::page_with(&mut app, "board");
    let drop = PluginEvent::Moved(PluginMove {
        node: "board".to_owned(),
        item: format!("card:task_{A}@2026-12-21"),
        to: "column:done".to_owned(),
        position: 1,
    });
    projects::send(&mut app, drop.clone());
    assert_eq!(held(&fixture, "due"), Some("2026-12-28".into()));
    assert_eq!(held(&fixture, "status"), Some("todo".into()));
    assert_eq!(held(&fixture, "kanban_order"), Some("a1".into()));
    assert_eq!(title(&app).as_deref(), Some("Done. Next: Mon, Dec 28"));
    // A window that still showed the card at the date just done.
    projects::send(&mut app, drop);
    assert_eq!(log(&fixture), ["2026-12-21 done"]);

    assert!(app.can_undo());
    app.undo();
    support::settle(&mut app);
    assert_eq!(held(&fixture, "due"), Some("2026-12-21".into()));
    assert_eq!(held(&fixture, "status"), Some("in-progress".into()));
}

#[test]
fn tasks_settings_exposes_a_single_reminders_switch() {
    let fixture = fixture(WEEKLY);
    let Some((mut app, _folder)) = opened(&fixture) else {
        return;
    };
    let section = "plugin-settings:tasks";
    let view = app
        .plugin_frame()
        .settings(section)
        .cloned()
        .expect("Tasks adds a settings page")
        .expect("Tasks settings draws");
    let switch = view
        .root()
        .children
        .iter()
        .find(|node| node.id == "reminders-enabled")
        .expect("Reminders checkbox shows");
    assert!(matches!(
        switch.kind,
        app_core::ViewKind::Input {
            value: InputValue::Checkbox(true),
            ..
        }
    ));

    app.send_plugin_event(
        &PluginPlace::Settings(section.to_owned()),
        &PluginEvent::Changed(app_core::Field {
            node: "reminders-enabled".to_owned(),
            value: InputValue::Checkbox(false),
        }),
    );
    support::settle(&mut app);
    let view = app
        .plugin_frame()
        .settings(section)
        .cloned()
        .unwrap()
        .unwrap();
    let switch = view
        .root()
        .children
        .iter()
        .find(|node| node.id == "reminders-enabled")
        .unwrap();
    assert!(matches!(
        switch.kind,
        app_core::ViewKind::Input {
            value: InputValue::Checkbox(false),
            ..
        }
    ));
}

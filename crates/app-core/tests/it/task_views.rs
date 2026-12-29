//! Seam 1: the Tasks page's views with the clock stopped. Today holds the
//! open tasks that are due by the end of today, overdue included, Next 7
//! days those due by the sixth day from today, overdue included, All every
//! task and Completed those done or cancelled. A project view holds the
//! project's tasks and a folder view Today, Next 7 days, All, Completed,
//! projects, and subfolder-backed My lists under the tasks root folder. Lists order tasks not done first,
//! then by due date with dated tasks first, then by priority, then by last
//! update. The sidebar lists the reorderable Views, Projects, and My lists,
//! each with how many open tasks it holds; filters narrow the view and
//! combine; and an overdue task shows its due date as a warning, in the
//! device's time zone.

use crate::support;
use app_core::{InputValue, PluginEvent};
use support::{
    FakeSystem, Fixture,
    tasks::{
        self, A, B, C, D, E, F, G, H, SidebarList, labels, project_file, rows, send, sidebar,
        task_file, text, with_tasks,
    },
};

const J: &str = "01jbcdefghjkmnpqrstvwxyz0j";
const K: &str = "01jbcdefghjkmnpqrstvwxyz0k";

/// A workspace whose clock reads 11:00 on 21 October 2026 in Toronto, with
/// tasks due before, on and after that day, one marked done, two without a
/// due date, one in a project and the Garden project itself.
fn garden() -> (Fixture, std::sync::Arc<FakeSystem>) {
    let in_garden = "project: '[[Garden]]'\n".to_owned();
    let fixture = Fixture::new(&[
        (
            "tasks/Water the beds.md",
            &task_file(
                A,
                "status: todo\npriority: medium\ndue: 2026-10-19\n",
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
        (
            // 23:30 in Toronto is already the 22nd in UTC.
            "tasks/Call the vet.md",
            &task_file(
                C,
                "status: in-progress\npriority: low\ndue: 2026-10-21T23:30:00-04:00\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
        (
            "tasks/Order seeds.md",
            &task_file(
                D,
                "status: todo\npriority: medium\ndue: 2026-10-22\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
        (
            "tasks/Mulch.md",
            &task_file(
                E,
                "status: done\npriority: medium\ndue: 2026-10-20\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
        (
            "tasks/Read the manual.md",
            &task_file(
                F,
                "status: todo\npriority: medium\n",
                "2026-10-02T10:00:00Z",
            ),
        ),
        (
            "Shed/Sharpen tools.md",
            &task_file(
                G,
                &format!("status: todo\npriority: high\n{in_garden}"),
                "2026-10-03T10:00:00Z",
            ),
        ),
        (
            "Sweep.md",
            &task_file(
                J,
                "status: todo\npriority: medium\n",
                "2026-10-04T10:00:00Z",
            ),
        ),
        ("projects/Garden/Garden.md", &project_file(H)),
    ]);
    let system = FakeSystem::new();
    system.set_clock("2026-10-21T15:00:00Z", "America/Toronto");
    (fixture, system)
}

fn view(app: &mut app_core::App, item: &str) -> Vec<String> {
    tasks::choose(app, "views", item);
    labels(app)
}

#[test]
fn today_next_7_days_all_and_completed_hold_the_tasks_their_rules_say_in_list_order() {
    let (fixture, system) = garden();
    let mut app = fixture.app_with(system);
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };

    assert_eq!(text(&app, "view").as_deref(), Some("Today"));
    assert_eq!(labels(&app), ["Water the beds", "Pay rent", "Call the vet"]);
    assert_eq!(
        view(&mut app, "view:week"),
        ["Water the beds", "Pay rent", "Call the vet", "Order seeds"]
    );
    assert_eq!(
        view(&mut app, "view:all"),
        [
            "Water the beds",
            "Pay rent",
            "Call the vet",
            "Order seeds",
            "Sharpen tools",
            "Read the manual",
            "Sweep",
            "Mulch",
        ]
    );
    assert_eq!(view(&mut app, "view:completed"), ["Mulch"]);
    assert_eq!(
        view(&mut app, "view:today"),
        ["Water the beds", "Pay rent", "Call the vet"]
    );
}

/// A cancelled task has nothing left to do, so it's in Completed with the
/// done ones, says it's cancelled, and is in no view of what's due.
#[test]
fn a_cancelled_task_is_among_the_completed_ones_and_no_longer_due() {
    let cancelled = "status: cancelled\npriority: medium\ndue: 2026-10-20\n";
    let done = "status: done\npriority: medium\ndue: 2026-10-21\n";
    let fixture = Fixture::new(&[
        (
            "tasks/Rent a tiller.md",
            &task_file(A, cancelled, "2026-10-01T10:00:00Z"),
        ),
        (
            "tasks/Mulch.md",
            &task_file(B, done, "2026-10-01T10:00:00Z"),
        ),
    ]);
    let system = FakeSystem::new();
    system.set_clock("2026-10-21T15:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };

    assert!(view(&mut app, "view:today").is_empty());
    assert!(view(&mut app, "view:week").is_empty());
    assert_eq!(view(&mut app, "view:completed"), ["Rent a tiller", "Mulch"]);
    let details: Vec<_> = rows(&app).into_iter().map(|row| row.detail).collect();
    assert_eq!(
        details,
        [
            Some("Cancelled \u{b7} Yesterday".to_owned()),
            Some("Today".to_owned())
        ]
    );
}

#[test]
fn a_project_view_holds_the_projects_tasks_and_a_list_view_holds_its_subfolder_tasks() {
    let fixture = Fixture::new(&[
        (
            "tasks/Groceries/Buy milk.md",
            &task_file(
                A,
                "status: todo\npriority: medium\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
        (
            "tasks/Personal/Call mom.md",
            &task_file(
                B,
                "status: todo\npriority: medium\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
        (
            "tasks/Sweep.md",
            &task_file(
                C,
                "status: todo\npriority: medium\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
        (
            "Shed/Sharpen tools.md",
            &task_file(
                G,
                "status: todo\npriority: high\nproject: '[[Garden]]'\n",
                "2026-10-03T10:00:00Z",
            ),
        ),
        ("projects/Garden/Garden.md", &project_file(H)),
    ]);
    let system = FakeSystem::new();
    system.set_clock("2026-10-21T15:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };

    tasks::choose(&mut app, "projects", &format!("project:project_{H}"));
    assert_eq!(text(&app, "view").as_deref(), Some("Garden"));
    assert_eq!(labels(&app), ["Sharpen tools"]);

    tasks::choose(&mut app, "my-lists", "list:Groceries");
    assert_eq!(text(&app, "view").as_deref(), Some("Groceries"));
    assert_eq!(labels(&app), ["Buy milk"]);

    tasks::choose(&mut app, "my-lists", "list:Personal");
    assert_eq!(text(&app, "view").as_deref(), Some("Personal"));
    assert_eq!(labels(&app), ["Call mom"]);
}

#[test]
fn lists_order_by_done_then_due_date_then_priority_then_last_update() {
    let task =
        |suffix: &str, properties: &str, updated: &str| task_file(suffix, properties, updated);
    let fixture = Fixture::new(&[
        (
            "tasks/Low.md",
            &task(
                A,
                "priority: low\ndue: 2026-10-25\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
        (
            "tasks/Urgent.md",
            &task(
                B,
                "priority: urgent\ndue: 2026-10-25\n",
                "2026-10-05T10:00:00Z",
            ),
        ),
        (
            "tasks/Newer.md",
            &task(
                C,
                "priority: medium\ndue: 2026-10-25\n",
                "2026-10-04T10:00:00Z",
            ),
        ),
        (
            "tasks/Older.md",
            &task(
                D,
                "priority: medium\ndue: 2026-10-25\n",
                "2026-10-02T10:00:00Z",
            ),
        ),
        (
            "tasks/Earlier.md",
            &task(
                E,
                "priority: low\ndue: 2026-10-24\n",
                "2026-10-09T10:00:00Z",
            ),
        ),
        (
            "tasks/Undated.md",
            &task(F, "priority: urgent\n", "2026-10-01T10:00:00Z"),
        ),
        (
            "tasks/Done.md",
            &task(
                G,
                "status: done\npriority: urgent\ndue: 2026-10-01\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
        // Another app may write the last update with its own offset or
        // with fractions of a second: these sort by the instant they name.
        (
            "tasks/Offset.md",
            &task(
                H,
                "priority: medium\ndue: 2026-10-25\n",
                "2026-10-03T08:00:00-04:00",
            ),
        ),
        (
            "tasks/Zulu.md",
            &task(
                J,
                "priority: medium\ndue: 2026-10-25\n",
                "2026-10-03T10:00:00Z",
            ),
        ),
        (
            "tasks/Fraction.md",
            &task(
                K,
                "priority: medium\ndue: 2026-10-25\n",
                "2026-10-03T10:00:00.5Z",
            ),
        ),
    ]);
    let system = FakeSystem::new();
    system.set_clock("2026-10-21T15:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };

    assert_eq!(
        view(&mut app, "view:all"),
        [
            "Earlier", "Urgent", "Older", "Zulu", "Fraction", "Offset", "Newer", "Low", "Undated",
            "Done"
        ]
    );
}

#[test]
fn the_sidebar_lists_the_views_then_a_view_per_project_then_my_lists_with_counts() {
    let (fixture, system) = garden();
    std::fs::create_dir_all(fixture.root.join("tasks/Groceries")).unwrap();
    std::fs::create_dir_all(fixture.root.join("tasks/Personal")).unwrap();
    std::fs::write(
        fixture.root.join("tasks/Groceries/Buy milk.md"),
        task_file(
            K,
            "status: todo\npriority: medium\n",
            "2026-10-01T10:00:00Z",
        ),
    )
    .unwrap();
    let mut app = fixture.app_with(system);
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    let item = |id: &str, label: &str, detail: Option<&str>| {
        (id.to_owned(), label.to_owned(), detail.map(str::to_owned))
    };

    assert_eq!(
        sidebar(&app),
        [
            SidebarList {
                id: "views".into(),
                items: vec![
                    item("view:today", "Today", Some("3")),
                    item("view:week", "Next 7 days", Some("4")),
                    item("view:all", "All", Some("8")),
                    item("view:completed", "Completed", None),
                ],
                selected: Some("view:today".into()),
            },
            SidebarList {
                id: "projects".into(),
                items: vec![item(&format!("project:project_{H}"), "Garden", Some("1"))],
                selected: None,
            },
            SidebarList {
                id: "my-lists".into(),
                items: vec![
                    item("list:Groceries", "Groceries", Some("1")),
                    item("list:Personal", "Personal", Some("0")),
                ],
                selected: None,
            },
        ]
    );

    // Picking a project moves the selection there.
    tasks::choose(&mut app, "projects", &format!("project:project_{H}"));
    let lists = sidebar(&app);
    assert_eq!(lists[0].selected, None);
    assert_eq!(lists[1].selected, Some(format!("project:project_{H}")));
}

fn changed(node: &str, value: InputValue) -> PluginEvent {
    PluginEvent::Changed(app_core::Field {
        node: node.to_owned(),
        value,
    })
}

fn choice(id: &str) -> InputValue {
    InputValue::Choice(Some(id.to_owned()))
}

#[test]
fn filters_for_status_project_list_and_due_date_narrow_the_view_and_combine() {
    let (fixture, system) = garden();
    std::fs::create_dir_all(fixture.root.join("tasks/Groceries")).unwrap();
    std::fs::write(
        fixture.root.join("tasks/Groceries/Buy milk.md"),
        task_file(
            K,
            "status: todo\npriority: medium\n",
            "2026-10-01T10:00:00Z",
        ),
    )
    .unwrap();
    let mut app = fixture.app_with(system);
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    tasks::choose(&mut app, "views", "view:all");

    send(&mut app, changed("filter-status", choice("done")));
    assert_eq!(labels(&app), ["Mulch"]);
    send(&mut app, changed("filter-status", choice("any")));

    send(
        &mut app,
        changed("filter-project", choice(&format!("is:project_{H}"))),
    );
    assert_eq!(labels(&app), ["Sharpen tools"]);
    send(&mut app, changed("filter-project", choice("none")));
    assert!(!labels(&app).contains(&"Sharpen tools".to_owned()));
    send(&mut app, changed("filter-project", choice("any")));

    send(&mut app, changed("filter-list", choice("is:Groceries")));
    assert_eq!(labels(&app), ["Buy milk"]);
    send(&mut app, changed("filter-list", choice("none")));
    assert!(!labels(&app).contains(&"Buy milk".to_owned()));
    send(&mut app, changed("filter-list", choice("any")));

    // Due on or before the 21st: overdue, today and tonight, done or not.
    send(
        &mut app,
        changed("filter-due", InputValue::Date(Some("2026-10-21".into()))),
    );
    assert_eq!(
        labels(&app),
        ["Water the beds", "Pay rent", "Call the vet", "Mulch"]
    );

    // Filters combine, and with the view.
    send(&mut app, changed("filter-status", choice("todo")));
    assert_eq!(labels(&app), ["Water the beds", "Pay rent"]);
    send(&mut app, changed("filter-list", choice("none")));
    assert_eq!(labels(&app), ["Water the beds", "Pay rent"]);
    tasks::choose(&mut app, "views", "view:completed");
    assert_eq!(labels(&app), Vec::<String>::new());
    assert_eq!(text(&app, "empty").as_deref(), Some("No tasks here"));

    send(&mut app, changed("filter-due", InputValue::Date(None)));
    send(&mut app, changed("filter-status", choice("any")));
    send(&mut app, changed("filter-list", choice("any")));
    assert_eq!(labels(&app), ["Mulch"]);
}

#[test]
fn lists_can_be_created_renamed_reordered_and_deleted_and_tasks_move_into_them() {
    let (fixture, system) = garden();
    let mut app = fixture.app_with(system);
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };

    // Create two lists backed by subfolders under `tasks/`.
    send(&mut app, PluginEvent::Pressed("new-list".into()));
    send(
        &mut app,
        PluginEvent::Named(app_core::PluginNaming {
            node: "new-list-name".into(),
            name: "Personal".into(),
        }),
    );
    assert!(fixture.root.join("tasks/Personal").is_dir());
    assert_eq!(text(&app, "view").as_deref(), Some("Personal"));

    // Create a task directly inside Personal.
    send(&mut app, PluginEvent::Pressed("new-task".into()));
    send(
        &mut app,
        PluginEvent::Named(app_core::PluginNaming {
            node: "new-task-name".into(),
            name: "Buy bread".into(),
        }),
    );
    assert!(fixture.root.join("tasks/Personal/Buy bread.md").exists());
    assert_eq!(labels(&app), ["Buy bread"]);

    send(&mut app, PluginEvent::Pressed("new-list".into()));
    send(
        &mut app,
        PluginEvent::Named(app_core::PluginNaming {
            node: "new-list-name".into(),
            name: "Grocery".into(),
        }),
    );
    assert!(fixture.root.join("tasks/Grocery").is_dir());

    // Reorder Views: move Completed to the top.
    send(
        &mut app,
        PluginEvent::Moved(app_core::PluginMove {
            node: "views".into(),
            item: "view:completed".into(),
            to: "views".into(),
            position: 0,
        }),
    );
    let lists = sidebar(&app);
    assert_eq!(lists[0].items[0].0, "view:completed");

    // Reorder My lists: move Grocery before Personal.
    send(
        &mut app,
        PluginEvent::Moved(app_core::PluginMove {
            node: "my-lists".into(),
            item: "list:Grocery".into(),
            to: "my-lists".into(),
            position: 0,
        }),
    );
    let lists = sidebar(&app);
    assert_eq!(
        lists[2]
            .items
            .iter()
            .map(|i| i.0.as_str())
            .collect::<Vec<_>>(),
        ["list:Grocery", "list:Personal"]
    );

    // Move task from Personal to Grocery via detail picker.
    tasks::choose(&mut app, "my-lists", "list:Personal");
    let task_id = rows(&app)[0].id.clone();
    send(
        &mut app,
        PluginEvent::Selected(app_core::Target {
            node: "tasks-no-date".into(),
            item: task_id,
        }),
    );
    send(&mut app, changed("selected-list", choice("is:Grocery")));
    assert!(fixture.root.join("tasks/Grocery/Buy bread.md").exists());
    assert!(!fixture.root.join("tasks/Personal/Buy bread.md").exists());

    // Rename empty Personal -> Home. The sidebar shows its field.
    send(&mut app, PluginEvent::Chosen("list-rename:Personal".into()));
    assert_eq!(tasks::sidebar(&app).last().unwrap().items.len(), 2);
    send(
        &mut app,
        PluginEvent::Named(app_core::PluginNaming {
            node: "rename-list-name:Personal".into(),
            name: "Home".into(),
        }),
    );
    assert!(fixture.root.join("tasks/Home").is_dir());
    assert!(!fixture.root.join("tasks/Personal").exists());

    // Delete empty Home.
    send(&mut app, PluginEvent::Chosen("list-delete:Home".into()));
    assert!(!fixture.root.join("tasks/Home").exists());
}

#[test]
fn tasks_created_outside_a_list_go_to_the_default_list_apple_style() {
    let (fixture, system) = garden();
    std::fs::create_dir_all(fixture.root.join("tasks/Grocery")).unwrap();
    std::fs::create_dir_all(fixture.root.join("tasks/Personal")).unwrap();
    let mut app = fixture.app_with(system);
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };

    // With no explicit default saved, the first list (`Grocery`) is default.
    tasks::choose(&mut app, "views", "view:today");
    tasks::add_task(&mut app, "Buy milk");
    tasks::add_task(&mut app, "Buy milk");
    assert!(fixture.root.join("tasks/Grocery/Buy milk.md").exists());
    assert!(fixture.root.join("tasks/Grocery/Buy milk 1.md").exists());

    // Set `Personal` as the default list.
    send(
        &mut app,
        PluginEvent::Chosen("list-default:Personal".into()),
    );
    tasks::choose(&mut app, "views", "view:all");
    tasks::add_task(&mut app, "Call dentist");
    assert!(fixture.root.join("tasks/Personal/Call dentist.md").exists());

    // Creating a task via Inbox Due today also lands in the default list.
    tasks::send_due(
        &mut app,
        PluginEvent::Submitted(app_core::Submission {
            node: "add-today".into(),
            fields: vec![app_core::Field {
                node: "today-name-0".into(),
                value: InputValue::Text("Pay electric bill".into()),
            }],
        }),
    );
    assert!(
        fixture
            .root
            .join("tasks/Personal/Pay electric bill.md")
            .exists()
    );

    // Renaming the default list keeps it as default.
    send(&mut app, PluginEvent::Chosen("list-rename:Personal".into()));
    send(
        &mut app,
        PluginEvent::Named(app_core::PluginNaming {
            node: "rename-list-name:Personal".into(),
            name: "Home".into(),
        }),
    );
    tasks::choose(&mut app, "views", "view:today");
    tasks::add_task(&mut app, "Water plants");
    assert!(fixture.root.join("tasks/Home/Water plants.md").exists());

    // Deleting an empty default list falls back to the remaining list.
    std::fs::create_dir_all(fixture.root.join("tasks/Errands")).unwrap();
    send(&mut app, PluginEvent::Chosen("list-default:Errands".into()));
    send(&mut app, PluginEvent::Chosen("list-delete:Errands".into()));
    assert!(!fixture.root.join("tasks/Errands").exists());
    tasks::add_task(&mut app, "Pick up apples");
    assert!(
        fixture
            .root
            .join("tasks/Grocery/Pick up apples.md")
            .exists()
    );
}

#[test]
fn a_task_due_before_today_in_the_devices_time_zone_shows_as_overdue() {
    // 19:00 on the 20th in Los Angeles is already the 21st in UTC.
    let fixture = Fixture::new(&[
        (
            "tasks/Yesterday.md",
            &task_file(A, "due: 2026-10-19\n", "2026-10-01T10:00:00Z"),
        ),
        (
            "tasks/Today.md",
            &task_file(B, "due: 2026-10-20\n", "2026-10-01T10:00:00Z"),
        ),
        (
            "tasks/Tonight.md",
            &task_file(
                C,
                "due: 2026-10-20T22:00:00-07:00\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
        (
            "tasks/Last week.md",
            &task_file(D, "status: done\ndue: 2026-10-13\n", "2026-10-01T10:00:00Z"),
        ),
        (
            "tasks/This morning.md",
            &task_file(E, "due: 2026-10-20T08:00:00Z\n", "2026-10-01T10:00:00Z"),
        ),
    ]);
    let system = FakeSystem::new();
    system.set_clock("2026-10-21T02:00:00Z", "America/Los_Angeles");
    let mut app = fixture.app_with(system);
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    tasks::choose(&mut app, "views", "view:all");

    let warnings: Vec<(String, Option<String>)> = rows(&app)
        .into_iter()
        .map(|row| (row.label, row.warning))
        .collect();

    // The warning is the overdue task's due date, in the device's zone.
    let overdue = Some("Yesterday".to_owned());
    assert_eq!(
        warnings,
        [
            ("Yesterday".to_owned(), overdue),
            ("Today".to_owned(), None),
            // 08:00 UTC on the 20th is 01:00 on the 20th in Los Angeles.
            ("This morning".to_owned(), None),
            ("Tonight".to_owned(), None),
            ("Last week".to_owned(), None),
        ]
    );
}

/// The project ends a row's detail, so a narrow row cuts it first.
#[test]
fn each_row_shows_its_due_date_priority_and_project_and_a_checkbox() {
    let (fixture, system) = garden();
    let mut app = fixture.app_with(system);
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    tasks::choose(&mut app, "views", "view:all");

    let shown: Vec<(String, Option<String>, Option<bool>)> = rows(&app)
        .into_iter()
        .map(|row| (row.label, row.detail, row.checked))
        .collect();

    let row = |label: &str, detail: Option<&str>, checked: bool| {
        (label.to_owned(), detail.map(str::to_owned), Some(checked))
    };
    assert_eq!(
        shown,
        [
            // Overdue, its due date shows as a warning instead.
            row("Water the beds", None, false),
            row("Pay rent", Some("Today · Urgent"), false),
            row("Call the vet", Some("11:30 PM · Low"), false),
            row("Order seeds", Some("Tomorrow"), false),
            row("Sharpen tools", Some("High · Garden"), false),
            row("Read the manual", None, false),
            row("Sweep", None, false),
            row("Mulch", Some("Yesterday"), true),
        ]
    );
}

#[test]
fn the_assignee_filter_lists_each_person_once_and_keeps_their_tasks() {
    let fixture = Fixture::new(&[
        (
            "tasks/Write the launch post.md",
            &task_file(
                A,
                "status: todo\npriority: medium\nassignee: Alice\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
        (
            "tasks/Book the venue.md",
            &task_file(
                B,
                "status: todo\npriority: medium\nassignee: bob\n",
                "2026-10-02T10:00:00Z",
            ),
        ),
        (
            "tasks/Review the post.md",
            &task_file(
                C,
                "status: todo\npriority: medium\nassignee: alice\n",
                "2026-10-03T10:00:00Z",
            ),
        ),
        (
            "tasks/Sweep.md",
            &task_file(
                D,
                "status: todo\npriority: medium\n",
                "2026-10-04T10:00:00Z",
            ),
        ),
    ]);
    let system = FakeSystem::new();
    system.set_clock("2026-10-21T15:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    tasks::choose(&mut app, "views", "view:all");
    tasks::show_filters(&mut app);

    let view = tasks::page(&app);
    let Some(app_core::ViewKind::Input { choices, .. }) =
        tasks::find(view.root(), "filter-assignee").map(|node| &node.kind)
    else {
        panic!("no assignee filter");
    };
    let shown: Vec<(&str, &str)> = choices
        .iter()
        .map(|choice| (choice.id.as_str(), choice.label.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("any", "Anyone"),
            ("none", "No one"),
            ("is:Alice", "Alice"),
            ("is:bob", "bob"),
        ]
    );

    send(&mut app, changed("filter-assignee", choice("is:Alice")));
    assert_eq!(labels(&app), ["Write the launch post", "Review the post"]);
    send(&mut app, changed("filter-assignee", choice("none")));
    assert_eq!(labels(&app), ["Sweep"]);
    send(&mut app, changed("filter-assignee", choice("any")));
    assert_eq!(labels(&app).len(), 4);
}

//! Seam 1: a task selected on the Tasks page shows its fields in the
//! page's right pane: status, priority, an assignee you save and clear, a
//! due date you set and clear, and a project picker with No project and
//! every project. Each change in the
//! pane, and each check in a Tasks list, writes against the revision it
//! showed: after an outside edit the write fails, the file keeps the
//! outside bytes, and the latest version shows.

use crate::support;
use app_core::{App, Choice, InputValue, PluginCheck, PluginEvent, ViewKind};
use support::{
    Fixture, settle,
    tasks::{
        self, A, B, C, H, find, pane_change, pane_input, pane_text, project_file, property, rows,
        select_in_pane, send, task_file, text, with_tasks,
    },
};

const CHANGED_ELSEWHERE: &str = "It changed elsewhere. Showing the latest version.";

fn workspace() -> Fixture {
    Fixture::new(&[
        (
            "tasks/Paint the fence.md",
            &task_file(
                A,
                "status: todo\npriority: medium\ndue: 2026-10-24\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
        ("projects/Garden/Garden.md", &project_file(H)),
        ("projects/Kitchen/Kitchen.md", &project_file(C)),
    ])
}

/// The task the right pane shows, standing for it in the calls below.
#[derive(Clone, Copy)]
struct Pane;

/// Select the task `path` holds on the Tasks page, so its fields show.
fn open_in_pane(app: &mut App, path: &str) -> Pane {
    let id = match path {
        "tasks/Paint the fence.md" => format!("task_{A}"),
        other => panic!("no task at {other}"),
    };
    select_in_pane(app, &id);
    Pane
}

/// An input of the right pane: its value and its choices, once it shows.
fn input(app: &App, _pane: Pane, node: &str) -> Option<(InputValue, Vec<Choice>)> {
    pane_input(app, node)
}

fn panel_text(app: &App, _pane: Pane, node: &str) -> Option<String> {
    pane_text(app, node)
}

/// Wait until the pane's input `node` holds `value`.
fn wait_for(app: &mut App, pane: Pane, node: &str, value: InputValue) {
    support::plugins::wait_until(app, &format!("the pane's {node} shows {value:?}"), |app| {
        input(app, pane, node).is_some_and(|(shown, _)| shown == value)
    });
}

fn change(app: &mut App, _pane: Pane, node: &str, value: InputValue) {
    pane_change(app, node, value);
    settle(app);
}

/// The ID of the name field a subtask shows while you rename it.
fn name_field(app: &App) -> String {
    fn find(node: &app_core::ViewNode) -> Option<String> {
        if matches!(node.kind, ViewKind::NameField { .. }) {
            return Some(node.id.clone());
        }
        node.children.iter().find_map(find)
    }
    let view = tasks::page(app);
    find(view.root()).expect("a subtask shows its name field")
}

fn choice(id: &str) -> InputValue {
    InputValue::Choice(Some(id.to_owned()))
}

fn ids(choices: &[Choice]) -> Vec<(String, String)> {
    choices
        .iter()
        .map(|choice| (choice.id.clone(), choice.label.clone()))
        .collect()
}

#[test]
fn a_selected_task_shows_status_priority_due_date_and_a_project_picker() {
    let fixture = workspace();
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };

    let tab = open_in_pane(&mut app, "tasks/Paint the fence.md");
    wait_for(&mut app, tab, "status", choice("todo"));

    let pairs = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(id, label)| ((*id).to_owned(), (*label).to_owned()))
            .collect()
    };
    let (_, statuses) = input(&app, tab, "status").unwrap();
    assert_eq!(
        ids(&statuses),
        pairs(&[
            ("todo", "To do"),
            ("in-progress", "In progress"),
            ("done", "Done"),
            ("cancelled", "Cancelled"),
        ])
    );
    let (priority, priorities) = input(&app, tab, "priority").unwrap();
    assert_eq!(priority, choice("medium"));
    assert_eq!(
        ids(&priorities),
        pairs(&[
            ("low", "Low"),
            ("medium", "Medium"),
            ("high", "High"),
            ("urgent", "Urgent")
        ])
    );
    assert_eq!(
        input(&app, tab, "assignee").unwrap().0,
        InputValue::Text(String::new())
    );
    assert_eq!(
        input(&app, tab, "due").unwrap().0,
        InputValue::Date(Some("2026-10-24".into()))
    );
    let (project, projects) = input(&app, tab, "project").unwrap();
    assert_eq!(project, choice("none"));
    let garden = format!("project_{H}");
    let kitchen = format!("project_{C}");
    assert_eq!(
        ids(&projects),
        pairs(&[
            ("none", "No project"),
            (&garden, "Garden"),
            (&kitchen, "Kitchen")
        ])
    );
}

#[test]
fn two_project_files_with_one_id_show_as_one_project_in_the_pane_the_filters_and_the_sidebar() {
    let garden = format!("project_{H}");
    let fixture = Fixture::new(&[
        (
            "tasks/Paint the fence.md",
            &task_file(
                A,
                "status: todo\npriority: medium\nproject: '[[Garden]]'\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
        ("projects/Garden/Garden.md", &project_file(H)),
        // A copy of the project's folder, made outside Noura.
        ("projects/Garden copy/Garden.md", &project_file(H)),
    ]);
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };

    let lists = tasks::sidebar(&app);
    assert_eq!(
        lists[1].items,
        [(
            format!("project:{garden}"),
            "Garden".to_owned(),
            Some("1".to_owned())
        )]
    );
    tasks::show_filters(&mut app);
    let page = tasks::page(&app);
    let Some(ViewKind::Input { choices, .. }) =
        find(page.root(), "filter-project").map(|node| &node.kind)
    else {
        panic!("the page has a project filter");
    };
    let filters: Vec<String> = choices.iter().map(|choice| choice.id.clone()).collect();
    assert_eq!(filters, ["any", "none", &format!("is:{garden}")]);

    let tab = open_in_pane(&mut app, "tasks/Paint the fence.md");
    wait_for(&mut app, tab, "project", choice(&garden));
    let (_, projects) = input(&app, tab, "project").unwrap();
    assert_eq!(
        ids(&projects),
        [
            ("none".to_owned(), "No project".to_owned()),
            (garden.clone(), "Garden".to_owned())
        ]
    );
}

#[test]
fn each_change_in_the_pane_writes_the_task_and_keeps_its_body() {
    let fixture = workspace();
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    let tab = open_in_pane(&mut app, "tasks/Paint the fence.md");
    wait_for(&mut app, tab, "status", choice("todo"));
    let read = || fixture.read("tasks/Paint the fence.md");

    change(&mut app, tab, "status", choice("in-progress"));
    assert_eq!(property(&read(), "status"), Some("in-progress".into()));
    wait_for(&mut app, tab, "status", choice("in-progress"));

    change(&mut app, tab, "priority", choice("urgent"));
    assert_eq!(property(&read(), "priority"), Some("urgent".into()));
    wait_for(&mut app, tab, "priority", choice("urgent"));

    change(
        &mut app,
        tab,
        "due",
        InputValue::Date(Some("2026-11-01".into())),
    );
    assert_eq!(property(&read(), "due"), Some("2026-11-01".into()));
    wait_for(
        &mut app,
        tab,
        "due",
        InputValue::Date(Some("2026-11-01".into())),
    );
    change(&mut app, tab, "due", InputValue::Date(None));
    assert_eq!(property(&read(), "due"), None);
    wait_for(&mut app, tab, "due", InputValue::Date(None));

    let garden = format!("project_{H}");
    change(&mut app, tab, "project", choice(&garden));
    assert_eq!(property(&read(), "project"), Some("[[Garden]]".into()));
    wait_for(&mut app, tab, "project", choice(&garden));
    change(&mut app, tab, "project", choice("none"));
    assert_eq!(property(&read(), "project"), None);
    wait_for(&mut app, tab, "project", choice("none"));

    let text = String::from_utf8(read()).unwrap();
    assert!(text.ends_with("---\nNotes.\n"), "{text}");
}

#[test]
fn the_assignee_saves_trimmed_shows_in_the_list_and_an_empty_one_clears_it() {
    let fixture = workspace();
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    tasks::choose(&mut app, "views", "view:all");
    let tab = open_in_pane(&mut app, "tasks/Paint the fence.md");
    wait_for(&mut app, tab, "status", choice("todo"));
    let read = || fixture.read("tasks/Paint the fence.md");

    change(
        &mut app,
        tab,
        "assignee",
        InputValue::Text("  Alice ".into()),
    );
    assert_eq!(property(&read(), "assignee"), Some("Alice".into()));
    wait_for(&mut app, tab, "assignee", InputValue::Text("Alice".into()));
    let text = String::from_utf8(read()).unwrap();
    assert!(
        text.contains("priority: medium\nassignee: Alice\ndue: 2026-10-24\n"),
        "{text}"
    );
    let row = rows(&app)
        .into_iter()
        .find(|row| row.label == "Paint the fence")
        .unwrap();
    assert!(
        row.detail
            .as_deref()
            .is_some_and(|detail| detail.contains("Alice")),
        "{:?}",
        row.detail
    );

    change(&mut app, tab, "assignee", InputValue::Text(" ".into()));
    assert_eq!(property(&read(), "assignee"), None);
    wait_for(&mut app, tab, "assignee", InputValue::Text(String::new()));
    assert!(
        String::from_utf8(read())
            .unwrap()
            .ends_with("---\nNotes.\n")
    );
}

/// A task holds its project's stable ID, so it stays with the project
/// through a rename and a move of the project's file.
#[test]
fn a_task_keeps_its_project_when_the_project_is_renamed_and_moved() {
    let garden = format!("project_{H}");
    let task = task_file(
        A,
        "status: todo\npriority: medium\nproject: '[[Garden]]'\n",
        "2026-10-01T10:00:00Z",
    );
    let fixture = Fixture::new(&[
        ("tasks/Paint the fence.md", &task),
        ("projects/Garden/Garden.md", &project_file(H)),
    ]);
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    let tab = open_in_pane(&mut app, "tasks/Paint the fence.md");
    wait_for(&mut app, tab, "project", choice(&garden));

    app.start_rename("projects/Garden/Garden.md");
    assert!(app.commit_rename("Allotment"));
    support::plugins::wait_until(&mut app, "the pane shows the new name", |app| {
        input(app, tab, "project").is_some_and(|(value, choices)| {
            value == choice(&garden)
                && ids(&choices).contains(&(garden.clone(), "Allotment".to_owned()))
        })
    });

    std::fs::rename(
        fixture.root.join("projects/Garden/Allotment.md"),
        fixture.root.join("Allotment.md"),
    )
    .unwrap();
    app.rescan();
    settle(&mut app);

    // Noura rewrote the task's link at the rename, and `[[Allotment]]`
    // still leads to the project after the move.
    wait_for(&mut app, tab, "project", choice(&garden));
    assert_eq!(
        fixture.read("tasks/Paint the fence.md"),
        String::from_utf8(task)
            .unwrap()
            .replace("[[Garden]]", "[[Allotment]]")
            .into_bytes()
    );
}

#[test]
fn after_an_outside_edit_a_pane_change_fails_and_the_pane_shows_the_latest_version() {
    let fixture = workspace();
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    let tab = open_in_pane(&mut app, "tasks/Paint the fence.md");
    wait_for(&mut app, tab, "status", choice("todo"));
    let outside = task_file(
        A,
        "status: todo\npriority: low\ndue: 2026-10-24\n",
        "2026-10-21T10:00:00Z",
    );
    std::fs::write(fixture.root.join("tasks/Paint the fence.md"), &outside).unwrap();

    change(&mut app, tab, "status", choice("done"));

    assert_eq!(fixture.read("tasks/Paint the fence.md"), outside);
    support::plugins::wait_until(&mut app, "the pane shows the latest version", |app| {
        input(app, tab, "priority").is_some_and(|(value, _)| value == choice("low"))
            && panel_text(app, tab, "notice").as_deref() == Some(CHANGED_ELSEWHERE)
    });
    assert_eq!(input(&app, tab, "status").unwrap().0, choice("todo"));

    // A change from the latest version goes in.
    change(&mut app, tab, "status", choice("done"));
    assert_eq!(
        property(&fixture.read("tasks/Paint the fence.md"), "status"),
        Some("done".into())
    );
    assert_eq!(
        property(&fixture.read("tasks/Paint the fence.md"), "priority"),
        Some("low".into())
    );
}

fn checked(id: &str, checked: bool) -> PluginEvent {
    PluginEvent::Checked(PluginCheck {
        node: format!("{}no-date", tasks::LISTS),
        item: id.to_owned(),
        checked,
    })
}

#[test]
fn checking_a_tasks_box_marks_it_done_and_unchecking_it_sets_it_back_to_todo() {
    let fixture = workspace();
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    tasks::choose(&mut app, "views", "view:all");
    let id = format!("task_{A}");
    let read = || fixture.read("tasks/Paint the fence.md");

    send(&mut app, checked(&id, true));
    assert_eq!(property(&read(), "status"), Some("done".into()));
    assert_eq!(rows(&app)[0].checked, Some(true));

    send(&mut app, checked(&id, false));
    assert_eq!(property(&read(), "status"), Some("todo".into()));
    assert_eq!(rows(&app)[0].checked, Some(false));
    assert_eq!(text(&app, "notice"), None);
}

#[test]
fn a_check_against_a_stale_revision_leaves_the_file_and_shows_the_latest_version() {
    let fixture = Fixture::new(&[
        (
            "tasks/Paint the fence.md",
            &task_file(
                A,
                "status: todo\npriority: medium\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
        (
            "tasks/Fix the gate.md",
            &task_file(
                B,
                "status: todo\npriority: medium\n",
                "2026-10-02T10:00:00Z",
            ),
        ),
    ]);
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    tasks::choose(&mut app, "views", "view:all");
    let outside = task_file(
        A,
        "status: todo\npriority: urgent\n",
        "2026-10-21T10:00:00Z",
    );
    std::fs::write(fixture.root.join("tasks/Paint the fence.md"), &outside).unwrap();

    send(&mut app, checked(&format!("task_{A}"), true));

    assert_eq!(fixture.read("tasks/Paint the fence.md"), outside);
    assert_eq!(text(&app, "notice").as_deref(), Some(CHANGED_ELSEWHERE));
    let shown = rows(&app);
    assert_eq!(shown[0].label, "Paint the fence");
    assert_eq!(shown[0].detail.as_deref(), Some("Urgent"));
    assert_eq!(shown[0].checked, Some(false));
}

/// The body of a task file's bytes, after its frontmatter.
fn body(bytes: &[u8]) -> String {
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    let after = text.splitn(3, "---\n").nth(2).unwrap_or_default();
    after.to_owned()
}

fn text_value(text: &str) -> InputValue {
    InputValue::Text(text.to_owned())
}

#[test]
fn the_description_and_subtasks_are_the_body_a_checklist_ending_it() {
    let fixture = workspace();
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    let path = "tasks/Paint the fence.md";
    let tab = open_in_pane(&mut app, path);
    wait_for(&mut app, tab, "description", text_value("Notes."));
    let frontmatter = |bytes: &[u8]| {
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        text[..text.len() - body(bytes).len()].to_owned()
    };
    let before = frontmatter(&fixture.read(path));

    change(&mut app, tab, "add-subtask", text_value("Buy paint"));
    change(
        &mut app,
        tab,
        "add-subtask",
        text_value("  Sand the boards "),
    );
    assert_eq!(
        body(&fixture.read(path)),
        "Notes.\n\n- [ ] Buy paint\n- [ ] Sand the boards\n"
    );
    // A subtask of only spaces adds nothing.
    change(&mut app, tab, "add-subtask", text_value("   "));
    assert_eq!(
        body(&fixture.read(path)),
        "Notes.\n\n- [ ] Buy paint\n- [ ] Sand the boards\n"
    );

    // Checking one off writes its box, and the description keeps its bytes.
    send(
        &mut app,
        PluginEvent::Checked(PluginCheck {
            node: "selected-subtasks".to_owned(),
            item: "subtask-0".to_owned(),
            checked: true,
        }),
    );
    assert_eq!(
        body(&fixture.read(path)),
        "Notes.\n\n- [x] Buy paint\n- [ ] Sand the boards\n"
    );

    // A new description keeps the checklist.
    change(
        &mut app,
        tab,
        "description",
        InputValue::Multiline("Two coats.\nLet it dry.".to_owned()),
    );
    assert_eq!(
        body(&fixture.read(path)),
        "Two coats.\nLet it dry.\n\n- [x] Buy paint\n- [ ] Sand the boards\n"
    );

    // Delete and rename go through the subtask's menu.
    send(&mut app, PluginEvent::Chosen("subtask-rename:1".to_owned()));
    let node = name_field(&app);
    send(
        &mut app,
        PluginEvent::Named(app_core::PluginNaming {
            node,
            name: "Sand the gate".to_owned(),
        }),
    );
    send(&mut app, PluginEvent::Chosen("subtask-delete:0".to_owned()));
    assert_eq!(
        body(&fixture.read(path)),
        "Two coats.\nLet it dry.\n\n- [ ] Sand the gate\n"
    );
    // The fields stay as they were.
    let after = frontmatter(&fixture.read(path));
    let without_updated = |text: &str| {
        text.lines()
            .filter(|line| !line.starts_with("updated:"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(without_updated(&after), without_updated(&before));
}

#[test]
fn after_an_outside_edit_a_description_change_fails_and_keeps_the_file() {
    let fixture = workspace();
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    let path = "tasks/Paint the fence.md";
    let tab = open_in_pane(&mut app, path);
    wait_for(&mut app, tab, "description", text_value("Notes."));
    let outside = task_file(
        A,
        "status: todo\npriority: medium\ndue: 2026-10-24\n",
        "2026-10-21T10:00:00Z",
    );
    std::fs::write(fixture.root.join(path), &outside).unwrap();

    change(
        &mut app,
        tab,
        "description",
        InputValue::Multiline("Mine.".to_owned()),
    );

    assert_eq!(fixture.read(path), outside);
    support::plugins::wait_until(&mut app, "the pane says it changed", |app| {
        panel_text(app, tab, "notice").as_deref() == Some(CHANGED_ELSEWHERE)
    });
}

#[test]
fn a_new_title_renames_the_file_and_the_task_keeps_its_id() {
    let fixture = workspace();
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    let tab = open_in_pane(&mut app, "tasks/Paint the fence.md");
    wait_for(&mut app, tab, "title", text_value("Paint the fence"));

    change(&mut app, tab, "title", text_value("Paint the gate"));

    assert!(!fixture.exists("tasks/Paint the fence.md"));
    let bytes = fixture.read("tasks/Paint the gate.md");
    assert_eq!(support::object_id(&bytes), format!("task_{A}"));
    wait_for(&mut app, tab, "title", text_value("Paint the gate"));

    // A name a file can't take keeps the old one and says why.
    change(&mut app, tab, "title", text_value("Paint/the gate"));
    assert!(fixture.exists("tasks/Paint the gate.md"));
    assert_eq!(
        panel_text(&app, tab, "notice").as_deref(),
        Some("Names can't contain \\ / : * ? \" < > or |.")
    );
}

/// Whatever the plugin hears first, what you typed goes to the task you
/// typed it in: here the pane shows another task by the time the text
/// arrives, as when the plugin answers slowly.
#[test]
fn text_that_arrives_after_another_task_shows_goes_to_the_one_you_typed_it_in() {
    let body = "Notes.\n\n- [ ] Sand\n- [ ] Prime\n";
    let file = |id| with_body(id, body);
    let fixture = Fixture::new(&[
        ("tasks/Fence.md", file(A).as_bytes()),
        ("tasks/Gate.md", file(B).as_bytes()),
    ]);
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    for (own, own_file, other, other_file) in [
        (A, "tasks/Fence.md", B, "tasks/Gate.md"),
        (B, "tasks/Gate.md", A, "tasks/Fence.md"),
    ] {
        let (own, other) = (format!("task_{own}"), format!("task_{other}"));
        for (label, typed, holds) in [
            ("Description", "Typed.", "\nTyped.\n\n- [ ] Sand"),
            ("Assignee", "Ada", "assignee: Ada\n"),
            ("Add subtask", "Paint", "- [ ] Paint\n"),
            ("Subtask", "Scrape", "- [ ] Scrape\n- [ ] Prime"),
            ("Title", "Renamed", ""),
        ] {
            select_in_pane(&mut app, &own);
            if label == "Subtask" {
                send(&mut app, PluginEvent::Chosen("subtask-rename:0".to_owned()));
            }
            let field = labeled(tasks::page(&app).root(), label)
                .unwrap_or_else(|| panic!("the pane shows {label}"));
            let before = fixture.read(other_file);
            select_in_pane(&mut app, &other);
            let text = typed.to_owned();
            send(
                &mut app,
                match label {
                    "Subtask" => PluginEvent::Named(app_core::PluginNaming {
                        node: field,
                        name: text,
                    }),
                    "Description" => PluginEvent::Changed(app_core::Field {
                        node: field,
                        value: InputValue::Multiline(text),
                    }),
                    _ => PluginEvent::Changed(app_core::Field {
                        node: field,
                        value: InputValue::Text(text),
                    }),
                },
            );
            assert_eq!(fixture.read(other_file), before, "{label}");
            if label == "Title" {
                assert!(fixture.exists("tasks/Renamed.md"), "{own_file}");
                std::fs::remove_file(fixture.root.join("tasks/Renamed.md")).unwrap();
                break;
            }
            let file = String::from_utf8(fixture.read(own_file)).unwrap();
            assert!(file.contains(holds), "{label}: {file}");
        }
        // Both are there again for the other direction.
        std::fs::write(fixture.root.join("tasks/Fence.md"), file(A)).unwrap();
        std::fs::write(fixture.root.join("tasks/Gate.md"), file(B)).unwrap();
        support::plugins::wait_until(&mut app, "both tasks show", |app| {
            let shown = rows(app);
            ["Fence", "Gate"]
                .iter()
                .all(|name| format!("{shown:?}").contains(name))
        });
    }
}

/// A subtask's new name goes nowhere once another app put another subtask
/// in its place.
#[test]
fn a_subtask_s_new_name_never_goes_to_the_one_that_took_its_place() {
    let task = |body: &str| with_body(A, body);
    let fixture = Fixture::new(&[("tasks/Fence.md", task("- [ ] Sand\n").as_bytes())]);
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    select_in_pane(&mut app, &format!("task_{A}"));
    send(&mut app, PluginEvent::Chosen("subtask-rename:0".to_owned()));
    let field = name_field(&app);
    let theirs = task("- [ ] Buy paint\n- [ ] Sand\n");
    std::fs::write(fixture.root.join("tasks/Fence.md"), &theirs).unwrap();
    support::plugins::wait_until(&mut app, "their subtask shows", |app| {
        labeled(tasks::page(app).root(), "Buy paint").is_some()
    });
    send(
        &mut app,
        PluginEvent::Named(app_core::PluginNaming {
            node: field,
            name: "Scrape".to_owned(),
        }),
    );
    assert_eq!(fixture.read("tasks/Fence.md"), theirs.as_bytes());
}

/// The file of the task `id`, whose body is `body`.
fn with_body(id: &str, body: &str) -> String {
    let file = task_file(id, "status: todo\n", "2026-10-01T10:00:00Z");
    String::from_utf8(file).unwrap().replace("Notes.\n", body)
}

/// The ID of the field or the item labeled `label` under `node`.
fn labeled(node: &app_core::ViewNode, label: &str) -> Option<String> {
    let named = match &node.kind {
        ViewKind::Editable { label, .. }
        | ViewKind::NameField { label, .. }
        | ViewKind::Item { label, .. } => label.as_str(),
        _ => "",
    };
    if named == label {
        return Some(node.id.clone());
    }
    node.children.iter().find_map(|child| labeled(child, label))
}

//! Seam 1: the Projects plugin against a real workspace folder. A new
//! project gets a folder of its own, starts planned, and opens in the
//! full-page Projects workspace; the sidebar lists every project with its
//! task count; the Projects page shows Board, List, and Files tabs; and
//! opening a project's overview note shows its lightweight inspector
//! panel.

use crate::support;
use std::time::{Duration, Instant};

use app_core::{
    Field, InputValue, PickerMark, PluginAction, PluginEvent, PluginPlace, SAVE_PAUSE, Target,
    ViewKind,
};
use support::{
    FakeSystem, Fixture, note, open_from_tree,
    projects::{
        self, items, listed, name_new_project, project_file, select_project, send, switch_tab,
        text_of, with_projects,
    },
    settle_saves,
    tasks::{A, B, C, D, E, H, find, property, task_file, with_tasks},
};

/// Garden, with its tasks, notes and files, beside another project and
/// its task.
fn garden() -> Fixture {
    let garden = format!("project_{H}");
    let kitchen = format!("project_{C}");
    // Tasks link to their project by its title.
    let link = |project: &str| match project {
        id if id == garden => "[[Garden]]".to_owned(),
        id if id == kitchen => "[[Kitchen]]".to_owned(),
        other => other.to_owned(),
    };
    let task = |suffix: &str, status: &str, more: &str, project: &str| {
        task_file(
            suffix,
            &format!(
                "status: {status}\npriority: medium\n{more}project: '{}'\n",
                link(project)
            ),
            "2026-10-01T10:00:00Z",
        )
    };
    Fixture::new(&[
        (
            "projects/Garden/Garden.md",
            &project_file(
                H,
                "status: active\nstart: 2026-10-05\nend: 2026-10-08\n",
                "Grow vegetables.\n",
            ),
        ),
        ("projects/Garden/Soil.md", &note(A, "Loam.\n")),
        (
            "projects/Garden/research/Compost.md",
            &note(B, "Turn it.\n"),
        ),
        ("projects/Garden/plan.pdf", b"%PDF-1.4\n"),
        ("projects/Garden/Sketch.md", b"A plain sketch.\n"),
        ("projects/Garden/Prune.md", &task(C, "done", "", &garden)),
        (
            "tasks/Weed.md",
            &task(A, "in-progress", "due: 2026-10-24\n", &garden),
        ),
        (
            "tasks/Water.md",
            &task(B, "todo", "due: 2026-11-02\n", &garden),
        ),
        (
            "projects/Kitchen/Kitchen.md",
            &project_file(C, "status: planned\n", ""),
        ),
        (
            "tasks/Paint.md",
            &task(D, "todo", "due: 2026-10-22\n", &kitchen),
        ),
    ])
}

fn item(id: &str, label: &str, detail: Option<&str>) -> (String, String, Option<String>) {
    (id.to_owned(), label.to_owned(), detail.map(str::to_owned))
}

#[test]
fn a_project_opens_with_its_status_overview_tasks_notes_files_and_dated_work() {
    let fixture = garden();
    let system = FakeSystem::new();
    system.set_clock("2026-10-21T15:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    let (Some(_tasks), Some(_projects)) = (with_tasks(&mut app), with_projects(&mut app)) else {
        return;
    };

    // Garden is active so it is selected first on the Projects page.
    let view = projects::page_with(&mut app, "status");
    let Some(ViewKind::Picker {
        chosen,
        options,
        mark,
        ..
    }) = find(view.root(), "status").map(|node| &node.kind)
    else {
        panic!("the page header has a status picker");
    };
    assert_eq!(*mark, PickerMark::Dot);
    assert_eq!(chosen.as_deref(), Some("active"));
    let statuses: Vec<&str> = options.iter().map(|opt| opt.label.as_str()).collect();
    assert_eq!(
        statuses,
        ["Planned", "Active", "On hold", "Completed", "Cancelled"]
    );

    // List tab shows the project's tasks.
    switch_tab(&mut app, "list");
    let list_view = projects::page_with(&mut app, "tasks");
    assert_eq!(
        items(list_view.root(), "tasks"),
        [
            item(&format!("task:task_{C}"), "Prune", Some("Done")),
            item(
                &format!("task:task_{B}"),
                "Water",
                Some("To do · Due Nov 2")
            ),
            item(
                &format!("task:task_{A}"),
                "Weed",
                Some("In progress · Due Oct 24")
            ),
        ]
    );

    // Files tab shows the overview Markdown, this month's dated work, notes and files.
    switch_tab(&mut app, "files");
    let files_view = projects::page_with(&mut app, "notes");
    assert!(matches!(
        find(files_view.root(), "overview-body").map(|node| &node.kind),
        Some(ViewKind::Markdown(body)) if body == "Grow vegetables."
    ));
    assert_eq!(
        items(files_view.root(), "notes"),
        [
            item(&format!("note:note_{B}"), "Compost", Some("research")),
            item(&format!("note:note_{A}"), "Soil", None),
        ]
    );
    assert_eq!(
        items(files_view.root(), "files"),
        [
            item("file:projects/Garden/plan.pdf", "plan.pdf", None),
            item("file:projects/Garden/Sketch.md", "Sketch.md", None),
        ]
    );
    // This month's dated work: the project's own and its tasks', and
    // nothing of other projects or other months.
    assert_eq!(
        items(files_view.root(), "dated"),
        [
            item(
                &format!("dated:project_{H}:start"),
                "Garden",
                Some("Starts Oct 5")
            ),
            item(&format!("dated:task_{A}:due"), "Weed", Some("Due Oct 24")),
        ]
    );

    // Opening the project's file in the note editor shows its body as a normal
    // note with an Open project action.
    let tab = open_from_tree(&mut app, "projects/Garden/Garden.md");
    assert_eq!(app.note(tab).unwrap().text(), "Grow vegetables.\n");
    let inspector = projects::panel_with(&mut app, tab, "open-project");
    assert!(find(inspector.root(), "open-project").is_some());
}

#[test]
fn opening_a_task_or_a_note_from_the_project_opens_it_in_the_editor() {
    let fixture = garden();
    let mut app = fixture.app();
    let (Some(_tasks), Some(_projects)) = (with_tasks(&mut app), with_projects(&mut app)) else {
        return;
    };

    switch_tab(&mut app, "list");
    projects::page_with(&mut app, "tasks");
    send(
        &mut app,
        PluginEvent::Activated(Target {
            node: "tasks".into(),
            item: format!("task:task_{A}"),
        }),
    );
    assert_eq!(app.active_tab().unwrap().title(), "Weed");

    switch_tab(&mut app, "files");
    projects::page_with(&mut app, "notes");
    send(
        &mut app,
        PluginEvent::Activated(Target {
            node: "notes".into(),
            item: format!("note:note_{B}"),
        }),
    );
    assert_eq!(app.active_tab().unwrap().title(), "Compost");

    // From the overview note's inspector, Open project jumps back to the Projects page.
    let tab = open_from_tree(&mut app, "projects/Garden/Garden.md");
    projects::panel_with(&mut app, tab, "open-project");
    app.send_plugin_event(
        &PluginPlace::Panel(tab),
        &PluginEvent::Pressed("open-project".to_owned()),
    );
    support::settle(&mut app);
    assert_eq!(app.active_tab().unwrap().title(), "Projects");
}

/// The overview you type in a new project survives saves, and a status
/// set while typing waits changes the file without losing the text.
#[test]
fn a_new_project_keeps_its_overview_typed_across_saves_and_a_status_change() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let (Some(_tasks), Some(_projects)) = (with_tasks(&mut app), with_projects(&mut app)) else {
        return;
    };
    name_new_project(&mut app, "Garden plan");
    let path = "Projects/Garden plan/Garden plan.md";
    // Open the project's overview note from the header menu.
    send(&mut app, PluginEvent::Chosen("open-overview".to_owned()));
    let tab = app.active_tab().expect("the overview note opens").id();
    let body = |fixture: &Fixture| {
        let text = String::from_utf8(fixture.read(path)).unwrap();
        text.split_once("\n---\n").unwrap().1.to_owned()
    };

    let mut typed = app.note(tab).unwrap().text().to_owned();
    for chunk in ["Beds and ", "paths  ", "first"] {
        let at = Instant::now();
        typed.push_str(chunk);
        app.edit_note(tab, 1, &typed, at);
        app.save_due_notes(at + SAVE_PAUSE);
        settle_saves(&mut app);
        assert_eq!(body(&fixture), typed);
    }

    // The plugin writes the status against the file's revision as its page
    // last drew it, and the page draws again only once the watch thread
    // lists the last save. Wait until it shows the overview as that save
    // left it: a change against the revision before it is refused, as one
    // against another app's edit would be.
    switch_tab(&mut app, "files");
    let saved = body(&fixture).trim().to_owned();
    support::plugins::wait_until(&mut app, "the page shows the saved overview", |app| {
        app.plugin_frame()
            .page(projects::PAGE)
            .cloned()
            .and_then(Result::ok)
            .is_some_and(|view| {
                matches!(
                    find(view.root(), "overview-body").map(|node| &node.kind),
                    Some(ViewKind::Markdown(shown)) if *shown == saved
                )
            })
    });

    // Far enough ahead that no save starts on its own before the change.
    let later = Instant::now() + Duration::from_secs(600);
    typed.push_str("\n- dig");
    app.edit_note(tab, 1, &typed, later);
    assert!(app.note(tab).unwrap().is_unsaved());
    projects::page_with(&mut app, "status");
    send(
        &mut app,
        PluginEvent::Changed(Field {
            node: "status".to_owned(),
            value: InputValue::Choice(Some("active".to_owned())),
        }),
    );
    settle_saves(&mut app);
    app.save_due_notes(later + SAVE_PAUSE);
    settle_saves(&mut app);

    assert_eq!(
        property(&fixture.read(path), "status"),
        Some("active".into())
    );
    assert_eq!(body(&fixture), typed);
    assert_eq!(app.note(tab).unwrap().text(), typed);
    assert!(!app.note(tab).unwrap().is_unsaved());
    assert_eq!(support::notice(&app), None);
}

#[test]
fn a_new_project_gets_a_folder_of_its_own_starts_planned_and_opens() {
    let fixture = Fixture::new(&[(
        "projects/Garden/Garden.md",
        &project_file(H, "status: active\n", "Overview.\n"),
    )]);
    let mut app = fixture.app();
    let (Some(_tasks), Some(_projects)) = (with_tasks(&mut app), with_projects(&mut app)) else {
        return;
    };

    // The sidebar offers New project under the projects, and the page doesn't.
    assert!(find(projects::sidebar(&app).root(), "new-project").is_some());
    assert!(find(projects::page(&app).root(), "new-project").is_none());
    send(&mut app, PluginEvent::Pressed("new-project".to_owned()));
    assert!(find(projects::sidebar(&app).root(), "new-project-name").is_some());
    // Nothing is written until you name it.
    assert!(!fixture.exists("projects/Kitchen"));
    name_new_project(&mut app, "Kitchen");

    let bytes = fixture.read("projects/Kitchen/Kitchen.md");
    match local_core::parse_markdown("Kitchen.md", &bytes) {
        local_core::ParsedMarkdown::Managed(object) => assert_eq!(object.object_type, "project"),
        other => panic!("not a project: {other:?}"),
    }
    assert_eq!(property(&bytes, "status"), Some("planned".into()));
    // The new project is selected immediately in the Projects workspace.
    let view = projects::page(&app);
    assert!(matches!(
        find(view.root(), "title").map(|node| &node.kind),
        Some(ViewKind::Heading { text, .. }) if text == "Kitchen"
    ));

    // A second project with a taken name gets the next free folder.
    name_new_project(&mut app, "Garden");
    assert_eq!(
        property(&fixture.read("projects/Garden 1/Garden 1.md"), "status"),
        Some("planned".into())
    );
    assert_eq!(
        fixture.read("projects/Garden/Garden.md"),
        project_file(H, "status: active\n", "Overview.\n")
    );
}

#[test]
fn the_projects_page_lists_every_project_with_its_status() {
    let in_garden = "status: todo\npriority: medium\nproject: '[[Garden]]'\n".to_owned();
    let fixture = Fixture::new(&[
        (
            "projects/Kitchen/Kitchen.md",
            // Another app wrote it without a status.
            &project_file(C, "", "Tiles.\n"),
        ),
        (
            "projects/Garden/Garden.md",
            &project_file(H, "status: on-hold\n", "Beds.\n"),
        ),
        (
            "tasks/Weed.md",
            &task_file(A, &in_garden, "2026-10-01T10:00:00Z"),
        ),
        (
            "tasks/Water.md",
            &task_file(B, &in_garden, "2026-10-01T10:00:00Z"),
        ),
        (
            "tasks/Paint.md",
            &task_file(
                D,
                "status: done\npriority: low\nproject: '[[Kitchen]]'\n",
                "2026-10-01T10:00:00Z",
            ),
        ),
        (
            "tasks/Read.md",
            &task_file(E, "status: todo\npriority: low\n", "2026-10-01T10:00:00Z"),
        ),
    ]);
    let mut app = fixture.app();
    let (Some(_tasks), Some(_projects)) = (with_tasks(&mut app), with_projects(&mut app)) else {
        return;
    };

    assert_eq!(
        listed(&app),
        [
            ("Garden".to_owned(), Some("2".to_owned())),
            ("Kitchen".to_owned(), Some("1".to_owned())),
        ]
    );
    // Garden is selected first; its heading names only the project, since
    // the status picker and columns already show its state.
    assert!(matches!(
        find(projects::page(&app).root(), "title").map(|node| &node.kind),
        Some(ViewKind::Heading { text, detail: None, .. }) if text == "Garden"
    ));

    // A project made outside Noura joins the sidebar list.
    support::write(
        &fixture.root,
        "projects/Attic/Attic.md",
        &project_file(D, "status: active\n", ""),
    );
    support::plugins::wait_until(&mut app, "the sidebar lists the new project", |app| {
        listed(app).len() == 3
    });
    assert_eq!(listed(&app)[0], ("Attic".to_owned(), None));
    select_project(&mut app, &format!("project_{D}"));
    assert!(matches!(
        find(projects::page(&app).root(), "title").map(|node| &node.kind),
        Some(ViewKind::Heading { text, detail: None, .. }) if text == "Attic"
    ));
}

/// The bytes of every task file in the workspace, by path.
fn task_files(fixture: &Fixture) -> Vec<(String, Option<Vec<u8>>)> {
    fixture
        .snapshot()
        .into_iter()
        .filter(|(path, bytes)| {
            bytes.as_deref().is_some_and(|bytes| {
                matches!(
                    local_core::parse_markdown(path, bytes),
                    local_core::ParsedMarkdown::Managed(object) if object.object_type == "task"
                )
            })
        })
        .collect()
}

#[test]
fn deleting_a_project_asks_first_then_trashes_only_its_file() {
    let fixture = garden();
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    let (Some(_tasks), Some(_projects)) = (with_tasks(&mut app), with_projects(&mut app)) else {
        return;
    };
    projects::page_with(&mut app, "project-menu");
    let tasks_before = task_files(&fixture);
    assert_eq!(tasks_before.len(), 4);
    let before = fixture.snapshot();

    // It asks first, and Cancel keeps the project.
    send(&mut app, PluginEvent::Chosen("delete".to_owned()));
    let view = projects::page(&app);
    assert_eq!(
        text_of(view.root(), "delete-warning").as_deref(),
        Some("The project file moves to the trash. Its tasks stay where they are.")
    );
    // The question floats beside the menu, so the page stays in place.
    assert!(matches!(
        &find(view.root(), "delete-section").unwrap().kind,
        ViewKind::Popover { anchor, .. } if anchor == "project-actions"
    ));
    assert_eq!(fixture.snapshot(), before);
    for close in [
        PluginEvent::Pressed("delete-cancel".to_owned()),
        PluginEvent::Cancelled("delete-section".to_owned()),
    ] {
        send(&mut app, PluginEvent::Chosen("delete".to_owned()));
        send(&mut app, close);
        assert!(find(projects::page(&app).root(), "delete-warning").is_none());
    }
    assert_eq!(fixture.snapshot(), before);

    send(&mut app, PluginEvent::Chosen("delete".to_owned()));
    app.send_plugin_event(
        &PluginPlace::Page(projects::PAGE.to_owned()),
        &PluginEvent::Pressed("delete-confirm".to_owned()),
    );
    support::settle(&mut app);

    assert!(!fixture.exists("projects/Garden/Garden.md"));
    assert!(system.in_bin("Garden.md").exists());
    assert_eq!(task_files(&fixture), tasks_before);
    // The rest of the project's folder stays.
    let mut expected = before;
    expected.retain(|(path, _)| path != "projects/Garden/Garden.md");
    assert_eq!(fixture.snapshot(), expected);
    support::plugins::wait_until(&mut app, "the sidebar no longer lists Garden", |app| {
        listed(app).iter().all(|(label, _)| label != "Garden")
    });
}

/// Switching the page's view asks Tasks for nothing while no file changed.
/// Tasks draws again after each command another plugin runs, so its redraws
/// count what Projects asked.
#[test]
fn switching_a_projects_view_lists_no_task_again() {
    let fixture = garden();
    let mut app = fixture.app();
    let (Some(_tasks), Some(_projects)) = (with_tasks(&mut app), with_projects(&mut app)) else {
        return;
    };
    switch_tab(&mut app, "list");
    projects::page_with(&mut app, "tasks");
    support::settle(&mut app);
    let asked = |app: &app_core::App| app.plugin_work_for_testing(support::tasks::PAGE).redraws;
    let before = asked(&app);
    for (tab, node) in [("board", "board"), ("list", "tasks"), ("files", "notes")] {
        switch_tab(&mut app, tab);
        projects::page_with(&mut app, node);
    }
    support::settle(&mut app);
    assert_eq!(asked(&app) - before, 0);
}

const TASKS_OFF: &str = "Turn on Tasks in Settings to see this project's tasks.";

#[test]
fn with_tasks_off_a_project_opens_with_its_status_and_overview_and_says_tasks_is_off() {
    let fixture = garden();
    let mut app = fixture.app();
    let (Some(_tasks), Some(_projects)) = (with_tasks(&mut app), with_projects(&mut app)) else {
        return;
    };
    assert!(
        app.act_on_plugin("tasks", PluginAction::SetEnabled(false)),
        "Tasks turns off"
    );
    support::settle(&mut app);

    // Board tab says Tasks is off, while the status picker still works.
    let board_view = projects::page_with(&mut app, "board-off");
    assert!(matches!(
        find(board_view.root(), "status").map(|node| &node.kind),
        Some(ViewKind::Picker { chosen: Some(status), .. }) if status == "active"
    ));
    assert_eq!(
        text_of(board_view.root(), "board-off").as_deref(),
        Some(TASKS_OFF)
    );
    assert!(find(board_view.root(), "board").is_none());

    // List tab also says Tasks is off.
    switch_tab(&mut app, "list");
    let list_view = projects::page_with(&mut app, "tasks-off");
    assert_eq!(
        text_of(list_view.root(), "tasks-off").as_deref(),
        Some(TASKS_OFF)
    );

    // Files tab still shows the project's overview, notes and files.
    switch_tab(&mut app, "files");
    let files_view = projects::page_with(&mut app, "dated-off");
    assert_eq!(
        text_of(files_view.root(), "dated-off").as_deref(),
        Some("Tasks is off, so tasks are left out.")
    );
    assert_eq!(items(files_view.root(), "notes").len(), 2);
    assert_eq!(items(files_view.root(), "files").len(), 2);

    // The sidebar lists projects without task counts.
    assert_eq!(
        listed(&app),
        [("Garden".to_owned(), None), ("Kitchen".to_owned(), None)]
    );

    // Turned on again, Tasks shows the project's board and counts once more.
    switch_tab(&mut app, "board");
    assert!(
        app.act_on_plugin("tasks", PluginAction::SetEnabled(true)),
        "Tasks turns on"
    );
    support::plugins::wait_until(&mut app, "the board and the counts come back", |app| {
        app.plugin_frame()
            .page(projects::PAGE)
            .cloned()
            .and_then(Result::ok)
            .is_some_and(|view| find(view.root(), "board").is_some())
            && listed(app)[0].1.as_deref() == Some("3")
    });
}

#[test]
fn a_note_copied_outside_noura_shows_once_in_its_project() {
    let fixture = garden();
    // A copy made in Finder holds the note's stable ID too.
    support::write(
        &fixture.root,
        "projects/Garden/Soil copy.md",
        &fixture.read("projects/Garden/Soil.md"),
    );
    let mut app = fixture.app();
    let (Some(_tasks), Some(_projects)) = (with_tasks(&mut app), with_projects(&mut app)) else {
        return;
    };

    assert!(find(projects::page_with(&mut app, "board").root(), "board").is_some());
    switch_tab(&mut app, "files");
    let view = projects::page_with(&mut app, "notes");

    let notes: Vec<String> = items(view.root(), "notes")
        .into_iter()
        .map(|(id, _, _)| id)
        .collect();
    assert_eq!(notes, [format!("note:note_{B}"), format!("note:note_{A}")]);
}

#[test]
fn the_project_page_shows_tasks_and_files_that_change_outside_noura() {
    let fixture = garden();
    let mut app = fixture.app();
    let (Some(_tasks), Some(_projects)) = (with_tasks(&mut app), with_projects(&mut app)) else {
        return;
    };
    switch_tab(&mut app, "list");
    projects::page_with(&mut app, "tasks");

    support::write(
        &fixture.root,
        "tasks/Mulch.md",
        &task_file(
            E,
            "status: todo\npriority: medium\nproject: '[[Garden]]'\n",
            "2026-10-01T10:00:00Z",
        ),
    );
    support::write(&fixture.root, "projects/Garden/seeds.csv", b"beans\n");

    support::plugins::wait_until(&mut app, "the list shows the new task", |app| {
        let view = projects::page(app);
        items(view.root(), "tasks")
            .iter()
            .any(|(_, label, _)| label == "Mulch")
    });
    switch_tab(&mut app, "files");
    support::plugins::wait_until(&mut app, "the files tab shows the new file", |app| {
        let view = projects::page(app);
        items(view.root(), "files")
            .iter()
            .any(|(_, label, _)| label == "seeds.csv")
    });
}

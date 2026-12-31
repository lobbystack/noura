//! The Tasks plugin through AccessKit: adding tasks from New task and from
//! the command palette without leaving the page; the sidebar's views and
//! counts; the list's sections with their counts; the task rows with their
//! checkboxes and overdue dates; and the selected task's details, edited
//! in place, with its assignee.

use crate::support;
use std::path::Path;

use app_core::InputValue;
use egui::{Event, Key, Modifiers, accesskit::Role};
use egui_kittest::kittest::{NodeT, Queryable};
use support::{
    files::task,
    kit::{Ui, focused, is_selected, labels, not_saved, open_page, send_late, type_while_held},
    press, press_with,
    scenes::{self, Scene},
    settle, wait_until,
};

/// The Tasks page in the rail.
const TASKS_PAGE: &str = "plugin:tasks:tasks";

/// The sections a task list shows, in order.
const SECTIONS: [&str; 5] = ["Overdue", "Today", "Upcoming", "No date", "Completed"];

/// The tasks the page lists, top to bottom, across its sections.
fn task_list(harness: &Ui) -> Vec<String> {
    SECTIONS
        .iter()
        .filter_map(|section| harness.query_by_role_and_label(Role::ListBox, section))
        .flat_map(|list| labels(list.get_all_by_role(Role::ListBoxOption)))
        .collect()
}

/// The tasks one section lists.
fn section(harness: &Ui, title: &str) -> Vec<String> {
    harness
        .query_by_role_and_label(Role::ListBox, title)
        .map(|list| labels(list.get_all_by_role(Role::ListBoxOption)))
        .unwrap_or_default()
}

/// The text a task's file holds.
fn file(folder: &Path, path: &str) -> String {
    std::fs::read_to_string(folder.join(path)).unwrap_or_default()
}

/// Whether the new task name field is empty and has the keyboard.
fn add_ready(harness: &Ui) -> bool {
    harness
        .query_by_role_and_label(Role::TextInput, "New task name")
        .is_some_and(|field| field.is_focused() && field.value().unwrap_or_default().is_empty())
}

/// Whether neither the old permanent input nor the on-demand name field is shown.
fn no_add_field(harness: &Ui) -> bool {
    harness
        .query_by_role_and_label(Role::TextInput, "Add task")
        .is_none()
        && harness
            .query_by_role_and_label(Role::TextInput, "New task name")
            .is_none()
}

/// The title of the active tab.
fn active_tab(harness: &Ui) -> Option<String> {
    harness
        .state()
        .app()
        .active_tab()
        .map(|tab| tab.title().to_owned())
}

/// The selected task's title field, once its details show.
fn title_value(harness: &Ui) -> Option<String> {
    harness
        .query_by_role_and_label(Role::TextInput, "Title")
        .and_then(|field| field.value())
}

fn type_text(harness: &mut Ui, text: &str) {
    harness.event(Event::Text(text.to_owned()));
    settle(harness);
}

fn status(folder: &Path, path: &str) -> String {
    let text = std::fs::read_to_string(folder.join(path)).unwrap();
    text.lines()
        .find_map(|line| line.strip_prefix("status: "))
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn new_task_creates_a_task_named_by_its_title_and_keeps_you_on_the_page() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    let today = harness.state().app().today().to_string();
    assert!(no_add_field(&harness));
    harness
        .get_by_role_and_label(Role::Button, "New task")
        .click();
    wait_until(&mut harness, add_ready);
    type_text(&mut harness, "Buy seeds");
    // Nothing reaches the folder until Return.
    assert!(!folder.join("tasks/Buy seeds.md").exists());
    press(&mut harness, Key::Enter);

    // The file is named after the title, and the task is due today, as
    // it was added in Today.
    wait_until(&mut harness, |_| folder.join("tasks/Buy seeds.md").exists());
    let text = file(&folder, "tasks/Buy seeds.md");
    assert!(text.contains("status: todo"), "{text}");
    assert!(text.contains(&format!("due: {today}")), "{text}");
    // The task shows in the list and its details beside it, the field
    // closes, and the page stays: no tab opens for it.
    wait_until(&mut harness, |harness| {
        section(harness, "Today") == ["Buy seeds"]
            && title_value(harness).as_deref() == Some("Buy seeds")
            && no_add_field(harness)
    });
    assert_eq!(active_tab(&harness).as_deref(), Some("Tasks"));
    assert_eq!(harness.state().app().tabs().len(), 1);

    // Escape closes the field and creates nothing.
    harness
        .get_by_role_and_label(Role::Button, "New task")
        .click();
    wait_until(&mut harness, add_ready);
    type_text(&mut harness, "Rake the leaves");
    press(&mut harness, Key::Escape);
    wait_until(&mut harness, no_add_field);
    assert!(!folder.join("tasks/Rake the leaves.md").exists());
}

#[test]
fn new_task_opens_the_name_field_without_leaving_the_page() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    wait_until(&mut harness, |harness| task_list(harness).len() == 2);
    assert!(no_add_field(&harness));
    let before = task_files(&folder);

    // New task, from the keyboard alone.
    harness
        .get_by_role_and_label(Role::Button, "New task")
        .focus();
    settle(&mut harness);
    press(&mut harness, Key::Space);
    wait_until(&mut harness, add_ready);
    assert_eq!(task_files(&folder), before);
    type_text(&mut harness, "Plan the trip");
    press(&mut harness, Key::Enter);

    wait_until(&mut harness, |harness| {
        title_value(harness).as_deref() == Some("Plan the trip") && no_add_field(harness)
    });
    // In All, a task gets no due date, and lists under No date.
    let text = file(&folder, "tasks/Plan the trip.md");
    assert!(!text.contains("due:"), "{text}");
    assert_eq!(
        section(&harness, "No date"),
        ["Read the manual", "Plan the trip"]
    );
    assert_eq!(active_tab(&harness).as_deref(), Some("Tasks"));

    // Pressed again, it opens and focuses the field again.
    harness
        .get_by_role_and_label(Role::ListBox, "No date")
        .get_by_role_and_label(Role::ListBoxOption, "Read the manual")
        .click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "New task")
        .click();
    wait_until(&mut harness, add_ready);
}

#[test]
fn new_task_in_the_command_palette_opens_tasks_with_the_name_field_ready() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    harness
        .state_mut()
        .app_mut()
        .open_page(app_core::FILES_PAGE, app_core::OpenAs::Kept);
    settle(&mut harness);

    press_with(&mut harness, Modifiers::COMMAND, Key::K);
    harness
        .get_by_role_and_label(Role::TextInput, "Search")
        .type_text("New task");
    settle(&mut harness);
    press(&mut harness, Key::Enter);

    wait_until(&mut harness, add_ready);
    assert_eq!(active_tab(&harness).as_deref(), Some("Tasks"));
    type_text(&mut harness, "Order seeds");
    press(&mut harness, Key::Enter);
    wait_until(&mut harness, |harness| {
        folder.join("tasks/Order seeds.md").exists() && no_add_field(harness)
    });
}

/// The files in the workspace's `tasks` folder, by name.
fn task_files(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder.join("tasks"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn the_sidebar_lists_the_views_projects_and_folders_with_open_counts() {
    let Some(Scene { mut harness, .. }) = scenes::build("tasks-page") else {
        return;
    };
    let views = harness.get_by_role_and_label(Role::ListBox, "Views");
    assert_eq!(
        labels(views.get_all_by_role(Role::ListBoxOption)),
        ["Today", "Next 7 days", "All", "Completed"]
    );
    let count = |harness: &Ui, list: &str, item: &str| {
        harness
            .get_by_role_and_label(Role::ListBox, list)
            .get_by_role_and_label(Role::ListBoxOption, item)
            .accesskit_node()
            .description()
    };
    assert_eq!(count(&harness, "Views", "Today"), Some("1".into()));
    assert_eq!(count(&harness, "Views", "Next 7 days"), Some("1".into()));
    assert_eq!(count(&harness, "Views", "All"), Some("2".into()));
    assert_eq!(count(&harness, "Views", "Completed"), None);
    let projects = harness.get_by_role_and_label(Role::ListBox, "Projects");
    assert_eq!(
        labels(projects.get_all_by_role(Role::ListBoxOption)),
        ["Garden"]
    );
    assert!(
        harness
            .query_by_role_and_label(Role::ListBox, "Folders")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::ListBox, "My lists")
            .is_some()
    );
    // The file tree shows under the section only with Files in every
    // sidebar on; it's off at first.
    assert!(
        harness
            .query_by_role_and_label(Role::TreeItem, "tasks")
            .is_none()
    );
    harness
        .state_mut()
        .app_mut()
        .set_files_in_every_sidebar(true);
    settle(&mut harness);
    harness.get_by_role_and_label(Role::TreeItem, "tasks");
    assert_eq!(task_list(&harness), ["Water the beds, Jan 6, 2020"]);

    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    wait_until(&mut harness, |harness| task_list(harness).len() == 2);
    assert_eq!(
        task_list(&harness),
        ["Water the beds, Jan 6, 2020", "Read the manual"]
    );

    // One arrow key moves to the next view.
    press(&mut harness, Key::ArrowDown);
    wait_until(&mut harness, |harness| task_list(harness).is_empty());
    assert_eq!(focused(&harness).as_deref(), Some("Completed"));
    harness.get_by_label("No tasks here");
    assert!(
        harness
            .query_by_label("Check off a task to see it here.")
            .is_none()
    );
}

/// The room for a task's details is there before you choose one, so the list
/// stays as it is when they show.
#[test]
fn choosing_a_task_leaves_the_list_where_it_is() {
    let Some(Scene { mut harness, .. }) = scenes::build("tasks-page") else {
        return;
    };
    let row = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::ListBox, "Overdue")
            .get_by_role_and_label(Role::ListBoxOption, "Water the beds, Jan 6, 2020")
            .rect()
    };
    let alone = row(&harness);
    assert!(title_value(&harness).is_none());

    harness
        .get_by_role_and_label(Role::ListBox, "Overdue")
        .get_by_role_and_label(Role::ListBoxOption, "Water the beds, Jan 6, 2020")
        .click();
    wait_until(&mut harness, |harness| title_value(harness).is_some());
    settle(&mut harness);

    let beside = row(&harness);
    let title = harness
        .get_by_role_and_label(Role::TextInput, "Title")
        .rect();
    assert_eq!(beside, alone);
    assert!(beside.right() < title.left(), "{beside:?} under {title:?}");
}

#[test]
fn the_list_groups_tasks_by_when_they_are_due_with_a_count_for_each_section() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    let today = harness.state().app().today();
    let day = |days: i64| {
        today
            .checked_add(jiff::Span::new().days(days))
            .unwrap()
            .to_string()
    };
    let write = |path: &str, text: String| std::fs::write(folder.join(path), text).unwrap();
    write(
        "tasks/Sow the peas.md",
        task("c", &format!("status: todo\ndue: {}\n", day(0)), "Notes.\n"),
    );
    write(
        "tasks/Mulch.md",
        task("d", &format!("status: todo\ndue: {}\n", day(3)), "Notes.\n"),
    );
    write(
        "tasks/Order tools.md",
        task(
            "e",
            &format!("status: todo\ndue: {}\n", day(30)),
            "Notes.\n",
        ),
    );
    write(
        "tasks/Fix the gate.md",
        task("f", "status: done\npriority: low\n", "Notes.\n"),
    );
    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    wait_until(&mut harness, |harness| task_list(harness).len() == 6);

    assert_eq!(
        section(&harness, "Overdue"),
        ["Water the beds, Jan 6, 2020"]
    );
    assert_eq!(section(&harness, "Today"), ["Sow the peas"]);
    assert_eq!(section(&harness, "Upcoming"), ["Mulch", "Order tools"]);
    assert_eq!(section(&harness, "No date"), ["Read the manual"]);
    assert_eq!(section(&harness, "Completed"), ["Fix the gate"]);
    // Each section's heading says how many tasks it holds.
    for (title, count) in [
        ("Overdue", "1"),
        ("Today", "1"),
        ("Upcoming", "2"),
        ("No date", "1"),
        ("Completed", "1"),
    ] {
        let heading = harness.get_by_role_and_label(Role::Heading, title);
        heading.get_by_label(count);
    }
    // A row's detail says its project, its due date and a priority that
    // isn't medium.
    let detail = |harness: &Ui, list: &str, row: &str| {
        harness
            .get_by_role_and_label(Role::ListBox, list)
            .get_by_role_and_label(Role::ListBoxOption, row)
            .accesskit_node()
            .description()
    };
    assert_eq!(
        detail(&harness, "Today", "Sow the peas"),
        Some("Today".into())
    );
    assert_eq!(
        detail(&harness, "No date", "Read the manual"),
        Some("High".into())
    );

    // Next 7 days holds what's overdue and due by the sixth day from now.
    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "Next 7 days")
        .click();
    wait_until(&mut harness, |harness| task_list(harness).len() == 3);
    assert_eq!(
        task_list(&harness),
        ["Water the beds, Jan 6, 2020", "Sow the peas", "Mulch"]
    );
    let views = harness.get_by_role_and_label(Role::ListBox, "Views");
    assert_eq!(
        views
            .get_by_role_and_label(Role::ListBoxOption, "Next 7 days")
            .accesskit_node()
            .description(),
        Some("3".into())
    );
    // In Today, each section has its title while there are two.
    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "Today")
        .click();
    wait_until(&mut harness, |harness| task_list(harness).len() == 2);
    let headings = |harness: &Ui, text: &str| {
        harness
            .get_all_by_role_and_label(Role::Heading, text)
            .count()
    };
    assert_eq!(headings(&harness, "Overdue"), 1);
    assert_eq!(headings(&harness, "Today"), 2);
    // Alone, the Today section needs no title under the page's.
    harness
        .get_by_role_and_label(Role::CheckBox, "Water the beds")
        .click();
    wait_until(&mut harness, |harness| {
        task_list(harness) == ["Sow the peas"]
    });
    assert_eq!(headings(&harness, "Today"), 1);
}

#[test]
fn a_rows_checkbox_marks_its_task_done_and_an_overdue_date_shows_as_a_warning() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    let row = harness.get_by_role_and_label(Role::ListBoxOption, "Water the beds, Jan 6, 2020");
    assert_eq!(row.accesskit_node().description(), None);
    assert!(harness.unnamed_widgets().is_empty());

    harness
        .get_by_role_and_label(Role::CheckBox, "Water the beds")
        .click();

    wait_until(&mut harness, |_| {
        status(&folder, "tasks/Water the beds.md") == "done"
    });
    // Done, it leaves Today.
    wait_until(&mut harness, |harness| task_list(harness).is_empty());

    // The notice puts it back, and so does ⌘Z, or Ctrl+Z, on the page.
    let undone = |harness: &mut Ui| {
        wait_until(harness, |harness| !task_list(harness).is_empty());
        assert_eq!(status(&folder, "tasks/Water the beds.md"), "todo");
    };
    harness.get_by_role_and_label(Role::Button, "Undo").click();
    undone(&mut harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Undo")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::CheckBox, "Water the beds")
        .click();
    wait_until(&mut harness, |harness| task_list(harness).is_empty());
    harness.get_by_role_and_label(Role::Button, "Undo");
    press_with(&mut harness, Modifiers::COMMAND, Key::Z);
    undone(&mut harness);
}

/// While you type, ⌘Z belongs to the text.
#[test]
fn undo_leaves_a_checked_task_alone_while_you_type() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    harness
        .get_by_role_and_label(Role::CheckBox, "Water the beds")
        .click();
    wait_until(&mut harness, |harness| task_list(harness).is_empty());
    harness
        .get_by_role_and_label(Role::Button, "New task")
        .click();
    wait_until(&mut harness, add_ready);
    type_text(&mut harness, "Buy");
    press_with(&mut harness, Modifiers::COMMAND, Key::Z);
    assert_eq!(status(&folder, "tasks/Water the beds.md"), "done");
}

/// As in the legacy app, a task opened from the file tree shows its text
/// at the editor's whole width, with no panel beside it, and the whole
/// formatting toolbar stays in the window.
#[test]
fn a_task_opens_from_the_tree_at_full_width_with_no_panel_beside_it() {
    let Some(Scene { mut harness, .. }) = scenes::build("tasks-page") else {
        return;
    };
    harness.set_size(egui::vec2(1100.0, 750.0));
    settle(&mut harness);
    // The tree shows on the Files page.
    open_page(&mut harness, "Files");
    harness
        .get_by_role_and_label(Role::TreeItem, "tasks")
        .click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::TreeItem, "Read the manual")
        .click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Document, "Note text")
            .is_some()
    });
    // The plugin answers on its own thread; give it time to.
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        harness.step();
    }
    settle(&mut harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Properties")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::RadioGroup, "Status")
            .is_none()
    );

    let toolbar = harness.get_by_role_and_label(Role::Toolbar, "Formatting");
    let buttons: Vec<_> = toolbar.get_all_by_role(Role::Button).collect();
    assert!(buttons.len() > 10, "{}", buttons.len());
    for button in &buttons {
        let rect = button.rect();
        let label = button.accesskit_node().label();
        assert!(
            rect.left() >= 0.0 && rect.right() <= 1100.0 && rect.bottom() <= 750.0,
            "{label:?} at {rect:?} leaves the window"
        );
    }
    assert!(buttons.iter().any(|button| {
        button
            .accesskit_node()
            .label()
            .is_some_and(|label| label.starts_with("Find"))
    }));
}

/// The items of the open menu labeled `label`.
fn menu_items(harness: &Ui, label: &str) -> Vec<String> {
    labels(harness.get_by_label(label).get_all_by_role(Role::MenuItem))
}

#[test]
fn a_task_rows_menu_opens_by_right_click_or_from_the_keyboard() {
    let Some(Scene { mut harness, .. }) = scenes::build("tasks-page") else {
        return;
    };
    wait_until(&mut harness, |harness| {
        task_list(harness) == ["Water the beds, Jan 6, 2020"]
    });
    harness
        .get_by_role_and_label(Role::ListBox, "Overdue")
        .get_by_role_and_label(Role::ListBoxOption, "Water the beds, Jan 6, 2020")
        .click_secondary();
    settle(&mut harness);

    assert_eq!(
        menu_items(&harness, "Actions for Water the beds"),
        [
            "Open",
            "Open in new tab",
            "Rename\u{2026}",
            "Mark as done",
            "Move to Trash"
        ]
    );
    assert!(harness.unnamed_widgets().is_empty());
    press(&mut harness, Key::Escape);
    assert!(
        harness
            .query_by_label("Actions for Water the beds")
            .is_none()
    );

    // The keyboard opens the same menu on the row it's on, with its first
    // item ready.
    assert_eq!(
        focused(&harness).as_deref(),
        Some("Water the beds, Jan 6, 2020")
    );
    press_with(&mut harness, Modifiers::SHIFT, Key::F10);
    assert_eq!(
        menu_items(&harness, "Actions for Water the beds"),
        [
            "Open",
            "Open in new tab",
            "Rename\u{2026}",
            "Mark as done",
            "Move to Trash"
        ]
    );
    assert_eq!(focused(&harness).as_deref(), Some("Open"));
    press(&mut harness, Key::Escape);
    press(&mut harness, Key::Menu);
    assert!(
        harness
            .query_by_label("Actions for Water the beds")
            .is_some()
    );
    press(&mut harness, Key::Escape);

    // A done task offers Mark as not done.
    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    wait_until(&mut harness, |harness| task_list(harness).len() == 2);
    harness
        .get_by_role_and_label(Role::CheckBox, "Read the manual")
        .click();
    wait_until(&mut harness, |harness| {
        task_list(harness) == ["Water the beds, Jan 6, 2020", "Read the manual"]
            && harness
                .get_by_role_and_label(Role::CheckBox, "Read the manual")
                .accesskit_node()
                .toggled()
                == Some(egui::accesskit::Toggled::True)
    });
    harness
        .get_by_role_and_label(Role::ListBox, "Completed")
        .get_by_role_and_label(Role::ListBoxOption, "Read the manual")
        .click_secondary();
    settle(&mut harness);
    assert_eq!(
        menu_items(&harness, "Actions for Read the manual"),
        [
            "Open",
            "Open in new tab",
            "Rename\u{2026}",
            "Mark as not done",
            "Move to Trash"
        ]
    );
}

#[test]
fn rename_shows_the_name_in_a_field_in_the_row_and_enter_saves_it() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    wait_until(&mut harness, |harness| {
        task_list(harness) == ["Water the beds, Jan 6, 2020"]
    });
    harness
        .get_by_role_and_label(Role::ListBox, "Overdue")
        .get_by_role_and_label(Role::ListBoxOption, "Water the beds, Jan 6, 2020")
        .click_secondary();
    settle(&mut harness);
    harness
        .get_by_label("Actions for Water the beds")
        .get_by_role_and_label(Role::MenuItem, "Rename\u{2026}")
        .click();

    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::TextInput, "Task name")
            .is_some_and(|field| field.is_focused())
    });
    let field = harness
        .get_by_role_and_label(Role::ListBox, "Overdue")
        .get_by_role_and_label(Role::TextInput, "Task name");
    assert_eq!(field.value().as_deref(), Some("Water the beds"));
    press_with(&mut harness, Modifiers::COMMAND, Key::A);
    type_text(&mut harness, "Water the roses");
    press(&mut harness, Key::Enter);

    wait_until(&mut harness, |_| {
        folder.join("tasks/Water the roses.md").exists()
    });
    assert!(!folder.join("tasks/Water the beds.md").exists());
    wait_until(&mut harness, |harness| {
        task_list(harness) == ["Water the roses, Jan 6, 2020"]
    });
    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, "Task name")
            .is_none()
    );
}

#[test]
fn the_selected_task_shows_beside_the_list_and_each_field_writes_its_file() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    harness.set_size(egui::vec2(1200.0, 800.0));
    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    wait_until(&mut harness, |harness| {
        task_list(harness).contains(&"Read the manual".to_owned())
    });
    assert!(title_value(&harness).is_none());

    harness
        .get_by_role_and_label(Role::ListBox, "No date")
        .get_by_role_and_label(Role::ListBoxOption, "Read the manual")
        .click();
    wait_until(&mut harness, |harness| {
        title_value(harness).as_deref() == Some("Read the manual")
    });
    assert!(harness.query_by_label("No task selected").is_none());
    assert!(harness.unnamed_widgets().is_empty());
    let shown = |harness: &Ui, picker: &str| {
        harness
            .get_by_role_and_label(Role::Button, picker)
            .accesskit_node()
            .value()
    };
    assert_eq!(shown(&harness, "Status").as_deref(), Some("To do"));
    assert_eq!(shown(&harness, "Priority").as_deref(), Some("High"));
    assert_eq!(shown(&harness, "Project").as_deref(), Some("No project"));
    assert_eq!(shown(&harness, "Due date").as_deref(), Some(""));
    let path = "tasks/Read the manual.md";
    let id = "task_01jbcdefghjkmnpqrstvwxyz0b";

    // Pick a menu's option.
    let pick = |harness: &mut Ui, picker: &str, option: &str| {
        harness.get_by_role_and_label(Role::Button, picker).click();
        settle(harness);
        let options = labels(harness.get_all_by_role(Role::MenuItemRadio));
        assert!(options.contains(&option.to_owned()), "{options:?}");
        harness
            .get_by_role_and_label(Role::MenuItemRadio, option)
            .click();
        settle(harness);
    };
    pick(&mut harness, "Status", "In progress");
    wait_until(&mut harness, |_| {
        file(&folder, path).contains("status: in-progress")
    });
    pick(&mut harness, "Priority", "Urgent");
    wait_until(&mut harness, |_| {
        file(&folder, path).contains("priority: urgent")
    });
    pick(&mut harness, "Project", "Garden");
    wait_until(&mut harness, |_| {
        file(&folder, path).contains("project: '[[Garden]]'")
    });
    wait_until(&mut harness, |harness| {
        shown(harness, "Project").as_deref() == Some("Garden")
    });

    // The date picker's shortcuts set the due date, and Clear takes it away.
    let tomorrow = harness.state().app().today().tomorrow().unwrap();
    harness
        .get_by_role_and_label(Role::Button, "Due date")
        .click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Tomorrow")
        .click();
    wait_until(&mut harness, |_| {
        file(&folder, path).contains(&format!("due: {tomorrow}"))
    });
    wait_until(&mut harness, |harness| {
        shown(harness, "Due date").as_deref() == Some("Tomorrow")
    });
    harness
        .get_by_role_and_label(Role::Button, "Due date")
        .click();
    settle(&mut harness);
    harness.get_by_role_and_label(Role::Button, "Clear").click();
    wait_until(&mut harness, |_| !file(&folder, path).contains("due:"));

    // The description is the body's text, and leaving it saves it.
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Description")
        .click();
    settle(&mut harness);
    press_with(&mut harness, Modifiers::COMMAND, Key::A);
    type_text(&mut harness, "Chapter two first.");
    press(&mut harness, Key::Tab);
    wait_until(&mut harness, |_| {
        file(&folder, path).ends_with("---\nChapter two first.\n")
    });

    // Subtasks go in with Return, as a checklist after the description.
    harness
        .get_by_role_and_label(Role::TextInput, "Add subtask")
        .click();
    settle(&mut harness);
    type_text(&mut harness, "Skim the index");
    press(&mut harness, Key::Enter);
    wait_until(&mut harness, |_| {
        file(&folder, path).contains("- [ ] Skim the index\n")
    });
    type_text(&mut harness, "Take notes");
    press(&mut harness, Key::Enter);
    wait_until(&mut harness, |_| {
        file(&folder, path)
            .ends_with("Chapter two first.\n\n- [ ] Skim the index\n- [ ] Take notes\n")
    });
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::ListBox, "Subtasks")
            .is_some_and(|list| {
                labels(list.get_all_by_role(Role::ListBoxOption))
                    == ["Skim the index", "Take notes"]
            })
    });
    harness
        .get_by_role_and_label(Role::ListBox, "Subtasks")
        .get_by_role_and_label(Role::CheckBox, "Skim the index")
        .click();
    wait_until(&mut harness, |_| {
        file(&folder, path).contains("- [x] Skim the index\n- [ ] Take notes\n")
    });

    // A new title renames the file, and the task keeps its stable ID.
    harness
        .get_by_role_and_label(Role::TextInput, "Title")
        .click();
    settle(&mut harness);
    press_with(&mut harness, Modifiers::COMMAND, Key::A);
    type_text(&mut harness, "Read the guide");
    press(&mut harness, Key::Enter);
    wait_until(&mut harness, |_| {
        folder.join("tasks/Read the guide.md").exists()
    });
    assert!(!folder.join(path).exists());
    let renamed = file(&folder, "tasks/Read the guide.md");
    assert!(renamed.contains(&format!("id: {id}")), "{renamed}");
    assert!(renamed.contains("- [x] Skim the index"), "{renamed}");
    wait_until(&mut harness, |harness| {
        section(harness, "No date") == ["Read the guide"]
            && title_value(harness).as_deref() == Some("Read the guide")
    });
}

/// Each painted text whose whole text is `text`, and whether it shows
/// cut short.
fn painted(harness: &Ui, text: &str) -> Vec<bool> {
    fn visit(shape: &egui::Shape, text: &str, found: &mut Vec<bool>) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    visit(shape, text, found);
                }
            }
            egui::Shape::Text(shape) if shape.galley.job.text == text => {
                found.push(shape.galley.elided);
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        visit(&clipped.shape, text, &mut found);
    }
    found
}

#[test]
fn a_rows_title_keeps_its_room_before_its_details() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    let title = "Write alt text for the catalogue photos";
    std::fs::write(
        folder.join(format!("tasks/{title}.md")),
        task(
            "c",
            "status: todo\npriority: high\nassignee: Theo\ndue: 2030-01-02\n\
             project: '[[Garden]]'\n",
            "Notes.\n",
        ),
    )
    .unwrap();
    harness.set_size(egui::vec2(1200.0, 800.0));
    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    wait_until(&mut harness, |harness| {
        task_list(harness).contains(&title.to_owned())
    });
    // With a task open beside the list, the list is at its narrowest.
    harness
        .get_by_role_and_label(Role::ListBox, "No date")
        .get_by_role_and_label(Role::ListBoxOption, "Read the manual")
        .click();
    wait_until(&mut harness, |harness| {
        title_value(harness).as_deref() == Some("Read the manual")
    });
    // The project ends the detail, so it's the first to give way.
    let row = harness.get_by_role_and_label(Role::ListBoxOption, title);
    let detail = row.accesskit_node().description().unwrap_or_default();
    assert!(
        detail.ends_with("Theo \u{b7} High \u{b7} Garden"),
        "{detail}"
    );

    // The title shows whole, and the detail is cut short.
    assert_eq!(painted(&harness, title), [false]);
    assert_eq!(painted(&harness, &detail), [true]);
}

#[test]
fn the_assignee_row_names_who_does_the_task_and_emptying_it_clears_it() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    harness.set_size(egui::vec2(1200.0, 800.0));
    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    wait_until(&mut harness, |harness| {
        task_list(harness).contains(&"Read the manual".to_owned())
    });
    harness
        .get_by_role_and_label(Role::ListBox, "No date")
        .get_by_role_and_label(Role::ListBoxOption, "Read the manual")
        .click();
    wait_until(&mut harness, |harness| {
        title_value(harness).as_deref() == Some("Read the manual")
    });
    let path = "tasks/Read the manual.md";
    let assignee = |harness: &Ui| {
        harness
            .query_by_role_and_label(Role::TextInput, "Assignee")
            .and_then(|field| field.value())
    };
    assert_eq!(assignee(&harness).as_deref(), Some(""));
    let detail = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::ListBox, "No date")
            .get_by_role_and_label(Role::ListBoxOption, "Read the manual")
            .accesskit_node()
            .description()
    };

    // Typing writes nothing until Return.
    harness
        .get_by_role_and_label(Role::TextInput, "Assignee")
        .click();
    settle(&mut harness);
    type_text(&mut harness, " Alice ");
    assert!(!file(&folder, path).contains("assignee:"));
    press(&mut harness, Key::Enter);
    wait_until(&mut harness, |_| {
        file(&folder, path).contains("priority: high\nassignee: Alice\n")
    });
    wait_until(&mut harness, |harness| {
        assignee(harness).as_deref() == Some("Alice")
            && detail(harness).as_deref() == Some("Alice \u{b7} High")
    });
    // The name sits after a person icon, as the due date sits after a
    // calendar, where the date's text starts.
    let field = harness.get_by_role_and_label(Role::TextInput, "Assignee");
    let name = field.get_by_role(Role::TextRun).rect();
    let due = harness
        .get_by_role_and_label(Role::Button, "Due date")
        .rect();
    assert!(
        (name.left() - field.rect().left() - 28.0).abs() < 1.0
            && (field.rect().left() - due.left()).abs() < 1.0,
        "the name at {name:?} doesn't line up with the due date's text in {due:?}"
    );

    // Escape puts the name back and writes nothing.
    harness
        .get_by_role_and_label(Role::TextInput, "Assignee")
        .click();
    settle(&mut harness);
    press_with(&mut harness, Modifiers::COMMAND, Key::A);
    type_text(&mut harness, "Bob");
    press(&mut harness, Key::Escape);
    settle(&mut harness);
    assert_eq!(assignee(&harness).as_deref(), Some("Alice"));
    assert!(file(&folder, path).contains("assignee: Alice\n"));

    // An empty name clears it when you leave the field.
    harness
        .get_by_role_and_label(Role::TextInput, "Assignee")
        .click();
    settle(&mut harness);
    press_with(&mut harness, Modifiers::COMMAND, Key::A);
    press(&mut harness, Key::Backspace);
    press(&mut harness, Key::Tab);
    wait_until(&mut harness, |_| !file(&folder, path).contains("assignee:"));
    wait_until(&mut harness, |harness| {
        assignee(harness).as_deref() == Some("") && detail(harness).as_deref() == Some("High")
    });
    assert!(file(&folder, path).ends_with("---\nNotes.\n"));
}

#[test]
fn return_on_a_task_edits_its_title_and_escape_puts_it_back() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    let row = harness.get_by_role_and_label(Role::ListBoxOption, "Water the beds, Jan 6, 2020");
    row.click();
    settle(&mut harness);
    press(&mut harness, Key::Enter);
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::TextInput, "Title")
            .is_some_and(|field| field.is_focused())
    });
    press_with(&mut harness, Modifiers::COMMAND, Key::A);
    type_text(&mut harness, "Something else");
    press(&mut harness, Key::Escape);
    settle(&mut harness);
    assert_eq!(title_value(&harness).as_deref(), Some("Water the beds"));
    assert!(folder.join("tasks/Water the beds.md").exists());
}

#[test]
fn in_a_narrow_window_a_tasks_details_go_under_the_list() {
    let Some(Scene { mut harness, .. }) = scenes::build("tasks-page") else {
        return;
    };
    harness.set_size(egui::vec2(640.0, 700.0));
    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    wait_until(&mut harness, |harness| {
        task_list(harness).contains(&"Read the manual".to_owned())
    });
    harness
        .get_by_role_and_label(Role::ListBox, "No date")
        .get_by_role_and_label(Role::ListBoxOption, "Read the manual")
        .click();
    wait_until(&mut harness, |harness| {
        title_value(harness).as_deref() == Some("Read the manual")
    });
    settle(&mut harness);

    let row = harness
        .get_by_role_and_label(Role::ListBox, "No date")
        .get_by_role_and_label(Role::ListBoxOption, "Read the manual")
        .rect();
    let title = harness
        .get_by_role_and_label(Role::TextInput, "Title")
        .rect();
    assert!(title.top() >= row.bottom(), "{title:?} beside {row:?}");
    assert!(title.left() < row.center().x, "{title:?} beside {row:?}");
    assert!(title.right() <= 640.0, "{title:?}");
}

#[test]
fn a_value_a_task_cant_have_names_its_field_and_what_to_do() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    std::fs::write(
        folder.join("tasks/Prune the roses.md"),
        task("d", "status: todo\ndue: someday\n", ""),
    )
    .unwrap();
    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    wait_until(&mut harness, |harness| {
        task_list(harness).contains(&"Prune the roses".to_owned())
    });
    harness
        .get_by_role_and_label(Role::ListBoxOption, "Prune the roses")
        .click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_label("The due date can't be read. Pick a new one.")
            .is_some()
    });
    settle(&mut harness);
    // It sits right under the due date, in line with what that shows.
    let said = harness
        .get_by_label("The due date can't be read. Pick a new one.")
        .rect();
    let due = harness
        .get_by_role_and_label(Role::Button, "Due date")
        .rect();
    assert!(
        (said.left() - due.left() - 8.0).abs() < 1.0,
        "{said:?} {due:?}"
    );
    assert!(said.top() >= due.bottom(), "{said:?} {due:?}");
    assert!(said.top() - due.bottom() < 16.0, "{said:?} {due:?}");
}

#[test]
fn a_task_keeps_its_project_when_an_event_takes_the_same_name() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    // The event sits nearer the top than the project, so a plain
    // `[[Garden]]` leads to it.
    support::files::write(
        &folder,
        "Garden.md",
        "---\nid: event_01jbcdefghjkmnpqrstvwxyz0e\ntype: event\nstart: 2026-11-01\n\
         created: 2026-11-01T10:00:00Z\nupdated: 2026-11-01T10:00:00Z\n---\n",
    );
    support::files::write(
        &folder,
        "tasks/Prune the roses.md",
        &task("d", "status: todo\nproject: '[[Garden]]'\n", ""),
    );
    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    wait_until(&mut harness, |harness| {
        task_list(harness).contains(&"Prune the roses".to_owned())
    });
    let row = harness.get_by_role_and_label(Role::ListBoxOption, "Prune the roses");
    assert_eq!(
        row.accesskit_node().description().as_deref(),
        Some("Garden")
    );
    row.click();
    wait_until(&mut harness, |harness| {
        title_value(harness).as_deref() == Some("Prune the roses")
    });
    let picker = harness.get_by_role_and_label(Role::Button, "Project");
    assert_eq!(picker.accesskit_node().value().as_deref(), Some("Garden"));
}

#[test]
fn links_in_a_tasks_description_open_their_notes_and_keep_the_text() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    let note = |id: &str| support::files::note(id, "Loam.\n");
    // The task's folder wins over the top of the workspace, as in a note.
    support::files::write(&folder, "Beds.md", &note("m"));
    support::files::write(&folder, "tasks/Beds.md", &note("n"));
    let text = task(
        "d",
        "status: todo\n",
        "Élan: see [[Beds]] and [[Beds|the plan]],\nthen [[Missing note]].\n",
    );
    support::files::write(&folder, "tasks/Prune the roses.md", &text);
    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    wait_until(&mut harness, |harness| {
        task_list(harness).contains(&"Prune the roses".to_owned())
    });
    harness
        .get_by_role_and_label(Role::ListBoxOption, "Prune the roses")
        .click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Link, "Beds")
            .is_some()
    });
    let field = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::MultilineTextInput, "Description")
            .rect()
    };
    let link = harness.get_by_role_and_label(Role::Link, "the plan").rect();
    assert!(field(&harness).contains_rect(link), "{link:?}");

    // The field shows the text whole while you edit it, and a click in a
    // link there places the caret.
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Description")
        .focus();
    harness.run_steps(3);
    let whole = harness.get_by_role_and_label(Role::Link, "the plan").rect();
    assert!(whole.width() > link.width() + 20.0, "{whole:?} {link:?}");
    harness
        .get_by_role_and_label(Role::Link, "the plan")
        .click();
    harness.run_steps(3);
    assert_eq!(active_tab(&harness).as_deref(), Some("Tasks"));
    harness.key_press(Key::Escape);
    harness.run_steps(3);
    assert_eq!(file(&folder, "tasks/Prune the roses.md"), text);

    // A link to no file says so and offers the note.
    harness
        .get_by_role_and_label(Role::Link, "Missing note")
        .click();
    wait_until(&mut harness, |harness| {
        harness.query_by_label("Couldn't open the link").is_some()
    });
    harness
        .get_by_role_and_label(Role::Link, "the plan")
        .click();
    wait_until(&mut harness, |harness| {
        active_tab(harness).as_deref() == Some("Beds")
    });
    let open = harness.state().app().active_tab().unwrap().file().unwrap();
    assert_eq!(open.relative_path, "tasks/Beds.md");
    assert_eq!(file(&folder, "tasks/Prune the roses.md"), text);
}

/// Edit the field `label`, which holds a link after an accent, at its
/// start: each edit moves the link off the bytes it was at.
pub(crate) fn edit_before_links(harness: &mut Ui, label: &str) {
    const TEXT: &str = "abé[[Beds]] 🌱[[Beds|plan é]]";
    let value = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::MultilineTextInput, label)
            .value()
            .unwrap_or_default()
    };
    let press = |harness: &mut Ui, key: Key, modifiers: Modifiers| {
        harness.key_press_modifiers(modifiers, key);
        harness.step();
    };
    harness
        .get_by_role_and_label(Role::MultilineTextInput, label)
        .focus();
    harness.run_steps(3);
    assert_eq!(value(harness), TEXT);
    let start = |harness: &mut Ui| press(harness, Key::ArrowUp, Modifiers::COMMAND);
    let mut typed = String::new();
    for letter in ["z", "é", "🌱", "👩‍🌾"] {
        start(harness);
        type_text(harness, letter);
        harness.step();
        typed.insert_str(0, letter);
        assert_eq!(value(harness), format!("{typed}{TEXT}"));
    }
    for _ in 0..12 {
        press(harness, Key::Z, Modifiers::COMMAND);
    }
    for _ in 0..12 {
        press(harness, Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    }
    press(harness, Key::A, Modifiers::COMMAND);
    harness.event(Event::Paste(TEXT.to_owned()));
    harness.step();
    assert_eq!(value(harness), TEXT);
    for paste in ["ü", "ß[[Beds]]é"] {
        start(harness);
        harness.event(Event::Paste(paste.to_owned()));
        harness.step();
    }
    assert_eq!(value(harness), format!("ß[[Beds]]éü{TEXT}"));
    start(harness);
    let mut left = value(harness).chars().count();
    while left > 0 {
        press(harness, Key::Delete, Modifiers::NONE);
        left -= 1;
    }
    assert_eq!(value(harness), "");
    press(harness, Key::Z, Modifiers::COMMAND);
    press(harness, Key::Escape, Modifiers::NONE);
    harness.run_steps(3);
    assert_eq!(value(harness), TEXT);
}

#[test]
fn a_tasks_description_takes_edits_before_a_link_after_an_accent() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    let text = task("d", "status: todo\n", "abé[[Beds]] 🌱[[Beds|plan é]]");
    support::files::write(&folder, "tasks/Prune the roses.md", &text);
    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    wait_until(&mut harness, |harness| {
        task_list(harness).contains(&"Prune the roses".to_owned())
    });
    harness
        .get_by_role_and_label(Role::ListBoxOption, "Prune the roses")
        .click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Link, "Beds")
            .is_some()
    });
    edit_before_links(&mut harness, "Description");
}

/// The contrast between two colors, as WCAG counts it.
fn contrast(one: egui::Color32, other: egui::Color32) -> f32 {
    let luminance = |color: egui::Color32| {
        let [red, green, blue, _] = egui::Rgba::from(color).to_array();
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    };
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

/// The edge of the checkbox painted last at `at`, and what's painted
/// behind it.
fn box_edge(harness: &Ui, at: egui::Rect) -> (egui::Color32, egui::Color32) {
    let mut behind = harness.ctx.global_style().visuals.panel_fill;
    let mut edge = None;
    for clipped in &harness.output().shapes {
        let egui::Shape::Rect(shape) = &clipped.shape else {
            continue;
        };
        let is_box = (shape.rect.width() - 16.0).abs() < 0.1
            && (shape.rect.height() - 16.0).abs() < 0.1
            && at.contains_rect(shape.rect);
        if is_box && !shape.stroke.is_empty() {
            edge = Some(shape.stroke.color);
        } else if shape.rect.contains_rect(at) && shape.fill.a() == 255 {
            behind = shape.fill;
        }
    }
    (edge.expect("the checkbox has an edge"), behind)
}

#[test]
fn an_unchecked_box_stands_out_at_rest_hovered_focused_and_selected() {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let Some(Scene { mut harness, .. }) = scenes::build("tasks-page") else {
            return;
        };
        harness.ctx.set_theme(theme);
        harness
            .get_by_role_and_label(Role::ListBox, "Views")
            .get_by_role_and_label(Role::ListBoxOption, "All")
            .click();
        settle(&mut harness);
        let check = |harness: &Ui, state: &str| {
            let at = harness
                .get_by_role_and_label(Role::CheckBox, "Water the beds")
                .rect();
            let (edge, behind) = box_edge(harness, at);
            let ratio = contrast(edge, behind);
            assert!(ratio >= 3.0, "{theme:?} {state}: {ratio}");
        };
        check(&harness, "at rest");
        harness
            .get_by_role_and_label(Role::CheckBox, "Water the beds")
            .hover();
        harness.run_steps(3);
        check(&harness, "hovered");
        harness
            .get_by_role_and_label(Role::ListBoxOption, "Water the beds, Jan 6, 2020")
            .click();
        settle(&mut harness);
        check(&harness, "selected");
        harness
            .get_by_role_and_label(Role::ListBoxOption, "Water the beds, Jan 6, 2020")
            .focus();
        harness.run_steps(3);
        check(&harness, "focused");
    }
}

/// The selected rows of every list in the Tasks sidebar.
fn chosen_in_sidebar(harness: &Ui) -> Vec<String> {
    ["Views", "Projects", "My lists"]
        .iter()
        .filter_map(|list| harness.query_by_role_and_label(Role::ListBox, list))
        .flat_map(|list| {
            // "My lists" may be empty.
            labels(
                list.query_all_by_role(Role::ListBoxOption)
                    .filter(is_selected),
            )
        })
        .collect()
}

fn click_view(harness: &Ui, list: &str, view: &str) {
    harness
        .get_by_role_and_label(Role::ListBox, list)
        .get_by_role_and_label(Role::ListBoxOption, view)
        .click();
}

/// Switching the view reads nothing from the disk while no file changed:
/// no walk of the folder, no listing of it, and no task's file.
#[test]
fn switching_the_view_reads_no_file_and_walks_no_folder() {
    let Some(Scene { mut harness, .. }) = scenes::build("tasks-page") else {
        return;
    };
    let before = harness.state().app().work_counts_for_testing();
    let draws = harness
        .state()
        .app()
        .plugin_work_for_testing(TASKS_PAGE)
        .draws;
    for (view, tasks) in [("All", 2), ("Today", 1), ("Next 7 days", 1), ("All", 2)] {
        click_view(&harness, "Views", view);
        wait_until(&mut harness, |harness| {
            chosen_in_sidebar(harness) == [view] && task_list(harness).len() == tasks
        });
    }
    let after = harness.state().app().work_counts_for_testing();
    assert_eq!(after.since(before), Default::default());
    // One draw of the page for each click.
    let drawn = harness
        .state()
        .app()
        .plugin_work_for_testing(TASKS_PAGE)
        .draws;
    assert_eq!(drawn - draws, 4);
}

/// The row you click shows as chosen on the next frame, and the row chosen
/// before in another list doesn't, before the plugin answers.
#[test]
fn a_click_moves_the_highlight_on_the_next_frame() {
    let Some(Scene { mut harness, .. }) = scenes::build("tasks-page") else {
        return;
    };
    assert_eq!(chosen_in_sidebar(&harness), ["Today"]);
    harness
        .state()
        .app()
        .pause_plugin_for_testing(TASKS_PAGE, true);
    click_view(&harness, "Projects", "Garden");
    // The frame that takes the click, and the next one.
    harness.step();
    harness.step();
    assert_eq!(chosen_in_sidebar(&harness), ["Garden"]);
    harness
        .state()
        .app()
        .pause_plugin_for_testing(TASKS_PAGE, false);
    settle(&mut harness);
    assert_eq!(chosen_in_sidebar(&harness), ["Garden"]);
}

/// Coming back to the window checks the folder once in the background.
#[test]
fn coming_back_to_the_window_checks_for_outside_changes() {
    let Some(Scene { mut harness, .. }) = scenes::build("tasks-page") else {
        return;
    };
    let before = harness.state().app().work_counts_for_testing();
    harness.event(egui::Event::WindowFocused(false));
    harness.step();
    harness.event(egui::Event::WindowFocused(true));
    wait_until(&mut harness, |harness| {
        let now = harness.state().app().work_counts_for_testing();
        now.since(before).checks == 1
    });
}

/// A checkbox changes on the next frame, however long the plugin takes.
/// The plugin's drawing wins once it answers.
#[test]
fn a_tick_shows_on_the_next_frame() {
    let Some(Scene { mut harness, .. }) = scenes::build("tasks-page") else {
        return;
    };
    click_view(&harness, "Views", "All");
    settle(&mut harness);
    let pause = |harness: &Ui, paused| {
        harness
            .state()
            .app()
            .pause_plugin_for_testing(TASKS_PAGE, paused);
    };
    let ticked = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::CheckBox, "Water the beds")
            .accesskit_node()
            .toggled()
    };
    assert_eq!(ticked(&harness), Some(egui::accesskit::Toggled::False));
    let before = harness.state().app().work_counts_for_testing();
    pause(&harness, true);
    harness
        .get_by_role_and_label(Role::CheckBox, "Water the beds")
        .click();
    harness.step();
    harness.step();
    assert_eq!(ticked(&harness), Some(egui::accesskit::Toggled::True));

    // The plugin moves the finished task, and lists the tasks without
    // reading their files again.
    pause(&harness, false);
    wait_until(&mut harness, |harness| {
        section(harness, "Completed") == ["Water the beds"]
    });
    let cost = harness
        .state()
        .app()
        .work_counts_for_testing()
        .since(before);
    assert_eq!((cost.walks, cost.objects_listed), (0, 0));
}

/// A double click on a repeating task's box: the first click gives the task
/// its next date, and the second lands on the box of that one.
#[test]
fn a_double_click_moves_a_repeating_task_on_once() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    let path = "tasks/Water the beds.md";
    let text = file(&folder, path);
    let text = text.replacen("status:", "repeat: FREQ=DAILY\nstatus:", 1);
    std::fs::write(folder.join(path), text).unwrap();
    click_view(&harness, "Views", "All");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::CheckBox, "Water the beds")
            .is_some()
    });
    settle(&mut harness);
    let days = || file(&folder, path).matches(" done 20").count();
    let click = |harness: &mut Ui| {
        let at = harness
            .get_by_role_and_label(Role::CheckBox, "Water the beds")
            .rect()
            .center();
        harness.hover_at(at);
        for pressed in [true, false] {
            harness.event(Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            harness.step();
        }
    };
    // A step of the test's clock is long for the time between two clicks.
    harness.ctx.options_mut(|options| {
        options.input_options.max_double_click_delay = 5.0;
    });
    click(&mut harness);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while days() == 0 || harness.state().app().plugin_frame().is_working() {
        assert!(std::time::Instant::now() < deadline, "the task never moved");
        harness.state_mut().app_mut().poll();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    harness.state_mut().app_mut().poll();
    harness.step();
    click(&mut harness);
    settle(&mut harness);
    assert_eq!(days(), 1);

    // A click of its own later counts.
    settle(&mut harness);
    for _ in 0..30 {
        harness.step();
    }
    click(&mut harness);
    settle(&mut harness);
    assert_eq!(days(), 2);
}

/// "Every month on the fourth Wednesday" and "Every month on the 23rd" are
/// one choice once cut short.
#[test]
fn the_repeat_menu_is_wide_enough_for_its_longest_rule() {
    let Some(Scene { mut harness, .. }) = scenes::build("tasks-page") else {
        return;
    };
    click_view(&harness, "Views", "All");
    let label = "Water the beds, Jan 6, 2020";
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::ListBoxOption, label)
            .is_some()
    });
    harness
        .get_by_role_and_label(Role::ListBoxOption, label)
        .click();
    wait_until(&mut harness, |harness| {
        title_value(harness).as_deref() == Some("Water the beds")
    });
    harness
        .get_all_by_role(Role::Button)
        .find(|button| button.accesskit_node().label().as_deref() == Some("Due date"))
        .expect("the details show the unified Schedule chip")
        .click();
    settle(&mut harness);
    harness
        .get_all_by_role(Role::Button)
        .find(|button| button.accesskit_node().label().as_deref() == Some("Repeat"))
        .expect("the schedule popover shows Repeat")
        .click();
    settle(&mut harness);
    let mut rules = 0;
    for option in harness.query_all_by_role(Role::MenuItemRadio) {
        let label = option.accesskit_node().label().unwrap();
        let text = harness.ctx.fonts_mut(|fonts| {
            let font = egui::FontId::proportional(app_ui::theme::BODY_SIZE);
            fonts
                .layout_no_wrap(label.clone(), font, egui::Color32::BLACK)
                .size()
                .x
        });
        assert!(option.rect().width() >= text + 36.0, "{label}");
        rules += 1;
    }
    assert_eq!(rules, 7);
}

/// Where each painted text whose whole text is `text` starts.
fn text_starts(harness: &Ui, text: &str) -> Vec<f32> {
    fn visit(shape: &egui::Shape, text: &str, found: &mut Vec<f32>) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    visit(shape, text, found);
                }
            }
            egui::Shape::Text(shape) if shape.galley.job.text == text => {
                found.push(shape.pos.x + shape.galley.rect.left());
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        visit(&clipped.shape, text, &mut found);
    }
    found
}

#[test]
fn past_dates_line_up_with_the_tasks_title_and_description() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    let path = "tasks/Water the beds.md";
    let text = file(&folder, path).replacen(
        "status:",
        "repeat: FREQ=DAILY\nrepeat_log:\n- 2019-12-14 done 2019-12-14T14:00:00Z\nstatus:",
        1,
    );
    std::fs::write(folder.join(path), text).unwrap();
    harness.set_size(egui::vec2(1200.0, 900.0));
    click_view(&harness, "Views", "All");
    let label = "Water the beds, Jan 6, 2020, Repeats";
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::ListBoxOption, label)
            .is_some()
    });
    harness
        .get_by_role_and_label(Role::ListBoxOption, label)
        .click();
    let section = |harness: &Ui| {
        harness
            .query_all_by_role(Role::Button)
            .find(|button| {
                let node = button.accesskit_node();
                node.data().is_expanded().is_some() && node.description().as_deref() == Some("1")
            })
            .map(|button| (button.rect(), button.accesskit_node().label().unwrap()))
    };
    wait_until(&mut harness, |harness| section(harness).is_some());
    let (rect, name) = section(&harness).unwrap();
    harness.hover_at(rect.center());
    harness.step();
    let press = |pressed| Event::PointerButton {
        pos: rect.center(),
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.event(press(true));
    harness.step();
    harness.event(press(false));
    let day = "Dec 14, 2019";
    wait_until(&mut harness, |harness| {
        !text_starts(harness, day).is_empty()
    });
    settle(&mut harness);
    let title = harness
        .get_all_by_role(Role::TextInput)
        .find(|field| field.accesskit_node().value().as_deref() == Some("Water the beds"))
        .expect("the details show the title")
        .rect()
        .left();
    // The list's row holds the title too, to the left of the details.
    let title = text_starts(&harness, "Water the beds")
        .into_iter()
        .find(|start| *start >= title)
        .expect("the details paint the title");
    for text in [name.as_str(), day] {
        let start = text_starts(&harness, text)
            .into_iter()
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            (start - title).abs() < 1.0,
            "{text} at {start}, not {title}"
        );
    }
}

/// Choose the task `title` among All and wait for its details.
fn choose_task(harness: &mut Ui, title: &str) {
    click_view(harness, "Views", "All");
    wait_until(harness, |harness| {
        task_list(harness).contains(&title.to_owned())
    });
    harness
        .get_by_role_and_label(Role::ListBoxOption, title)
        .click();
    wait_until(harness, |harness| {
        title_value(harness).as_deref() == Some(title)
    });
}

#[test]
fn text_you_type_in_a_task_never_overwrites_a_change_made_elsewhere() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    let harness = &mut harness;
    choose_task(harness, "Read the manual");
    let path = "tasks/Read the manual.md";
    let description = (Role::MultilineTextInput, "Description");
    let shows = |text: &'static str| {
        move |harness: &Ui| {
            harness
                .query_by_role_and_label(Role::MultilineTextInput, "Description")
                .and_then(|field| field.value())
                .is_some_and(|value| value == text)
        }
    };

    // Another app writes the file between the key that sends your text and
    // the plugin's answer.
    let mine = " Mine,\n\n*kept*  as typed. ";
    type_while_held(harness, TASKS_PAGE, description, mine);
    let theirs = file(&folder, path).replace("Notes.", "Theirs.");
    std::fs::write(folder.join(path), theirs).unwrap();
    harness
        .state()
        .app()
        .pause_plugin_for_testing(TASKS_PAGE, false);
    wait_until(harness, |harness| {
        harness.query_by_label("Your text wasn't saved").is_some()
    });
    // The buttons stay beside the text, in the narrowest window too.
    let size = harness.ctx.content_rect().size();
    for size in [egui::vec2(640.0, 420.0), size] {
        harness.set_size(size);
        settle(harness);
        let title = harness.get_by_label("Your text wasn't saved").rect();
        let copy = harness.get_by_role_and_label(Role::Button, "Copy text");
        assert!(copy.rect().left() >= title.right(), "{title:?}");
        assert!(copy.rect().top() < title.bottom(), "{title:?}");
        assert!(title.height() < 30.0, "the title stays on one line");
    }
    harness
        .get_by_role_and_label(Role::Button, "Copy text")
        .click();
    let mut copied = None;
    for _ in 0..4 {
        harness.step();
        let commands = harness.output().platform_output.commands.clone();
        copied = copied.or(commands.into_iter().find_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text),
            _ => None,
        }));
    }
    assert_eq!(copied.as_deref(), Some(mine));
    settle(harness);
    assert!(harness.state().app().notice().is_none());
    assert_eq!(harness.state().app().notice_text(), None);
    wait_until(harness, shows("Theirs."));
    assert!(file(&folder, path).ends_with("---\nTheirs.\n"));

    // Your text leaves its field just before the window shows a change the
    // plugin drew already.
    let late = InputValue::Multiline("Late.".to_owned());
    send_late(harness, TASKS_PAGE, "selected-description:", late, "Notes.");
    not_saved(harness);
    assert!(file(&folder, path).ends_with("---\nTheirs.\n"));

    // A change elsewhere to something else leaves your text alone, and
    // stays too.
    type_while_held(harness, TASKS_PAGE, description, "Mine again.");
    let theirs = file(&folder, path).replace("priority: high", "priority: low");
    std::fs::write(folder.join(path), theirs).unwrap();
    harness
        .state()
        .app()
        .pause_plugin_for_testing(TASKS_PAGE, false);
    wait_until(harness, |_| {
        file(&folder, path).ends_with("---\nMine again.\n")
    });
    assert!(file(&folder, path).contains("priority: low"));

    // Two texts of yours before the plugin answers: the second one stays.
    wait_until(harness, shows("Mine again."));
    harness
        .state()
        .app()
        .pause_plugin_for_testing(TASKS_PAGE, true);
    for text in ["First.", "Second."] {
        let text = InputValue::Multiline(text.to_owned());
        send_late(
            harness,
            TASKS_PAGE,
            "selected-description:",
            text,
            "Mine again.",
        );
    }
    harness
        .state()
        .app()
        .pause_plugin_for_testing(TASKS_PAGE, false);
    wait_until(harness, |_| file(&folder, path).ends_with("---\nSecond.\n"));
    assert!(harness.state().app().notice().is_none());
}

#[test]
fn a_task_moved_to_the_trash_from_its_menu_comes_back() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    let harness = &mut harness;
    let path = "tasks/Water the beds.md";
    let before = file(&folder, path);
    let row = "Water the beds, Jan 6, 2020";
    for undo_with_keys in [false, true] {
        wait_until(harness, |harness| task_list(harness) == [row]);
        harness
            .get_by_role_and_label(Role::ListBoxOption, row)
            .click_secondary();
        settle(harness);
        harness
            .get_by_role_and_label(Role::MenuItem, "Move to Trash")
            .click();
        wait_until(harness, |harness| task_list(harness).is_empty());
        assert!(!folder.join(path).exists());

        if undo_with_keys {
            press_with(harness, Modifiers::COMMAND, Key::Z);
        } else {
            harness.get_by_role_and_label(Role::Button, "Undo").click();
        }
        settle(harness);
        assert_eq!(file(&folder, path), before);
    }
    wait_until(harness, |harness| task_list(harness) == [row]);
}

#[test]
fn the_ticktick_schedule_popover_holds_time_reminder_and_custom_repeat_without_a_card_box() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("tasks-page")
    else {
        return;
    };
    let path = "tasks/Water the beds.md";
    let text = file(&folder, path).replacen(
        "status:",
        "repeat: FREQ=WEEKLY;BYDAY=MO\nrepeat_log:\n- 2019-12-30 done 2019-12-30T14:00:00Z\nstatus:",
        1,
    );
    std::fs::write(folder.join(path), text).unwrap();
    harness.set_size(egui::vec2(1200.0, 900.0));
    click_view(&harness, "Views", "All");

    // Repeating rows carry the subtle repeat marker in AccessKit.
    let repeating_label = "Water the beds, Jan 6, 2020, Repeats";
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::ListBoxOption, repeating_label)
            .is_some()
    });
    harness
        .get_by_role_and_label(Role::ListBoxOption, repeating_label)
        .click();
    wait_until(&mut harness, |harness| {
        title_value(harness).as_deref() == Some("Water the beds")
    });

    // No inline card box or standalone Repeat control in the details pane.
    assert!(
        harness.query_all_by_role(Role::Button).all(|button| button
            .accesskit_node()
            .label()
            .as_deref()
            != Some("Repeat")),
        "Repeat belongs inside the Schedule popover, not inline in details"
    );
    // Past occurrences section is titled History, not Past dates.
    assert!(
        harness.query_all_by_role(Role::Button).any(|button| button
            .accesskit_node()
            .label()
            .as_deref()
            == Some("History")),
        "past occurrences section should be named History"
    );
    assert!(
        harness.query_all_by_role(Role::Button).all(|button| button
            .accesskit_node()
            .label()
            .as_deref()
            != Some("Past dates")),
    );

    // Open the unified Schedule popover from the Due date chip.
    harness
        .get_all_by_role(Role::Button)
        .find(|button| button.accesskit_node().label().as_deref() == Some("Due date"))
        .expect("the details show the unified Schedule chip")
        .click();
    settle(&mut harness);

    for control in [
        "Today",
        "Tomorrow",
        "Next week",
        "Time",
        "Reminder",
        "Repeat",
        "Clear",
        "Done",
    ] {
        assert!(
            harness.query_all_by_role(Role::Button).any(|button| button
                .accesskit_node()
                .label()
                .as_deref()
                == Some(control)),
            "Schedule popover should show {control}"
        );
    }

    // Open Repeat -> Custom and toggle Wednesday in the circular weekday strip.
    harness
        .get_all_by_role(Role::Button)
        .find(|button| button.accesskit_node().label().as_deref() == Some("Repeat"))
        .unwrap()
        .click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::MenuItemRadio, "Custom")
        .click();
    settle(&mut harness);

    for control in ["Interval", "Unit"] {
        assert!(
            harness.query_all_by_role(Role::Button).any(|button| button
                .accesskit_node()
                .label()
                .as_deref()
                == Some(control)),
            "Custom repeat popover should show {control}"
        );
    }
    for segment in ["Completion", "Never", "On date", "After"] {
        assert!(
            harness
                .query_by_role_and_label(Role::RadioButton, segment)
                .is_some()
                || harness.query_all_by_role(Role::Button).any(|button| button
                    .accesskit_node()
                    .label()
                    .as_deref()
                    == Some(segment)),
            "Custom repeat popover should show segmented option {segment}"
        );
    }
    for weekday in [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ] {
        assert!(
            harness
                .query_by_role_and_label(Role::CheckBox, weekday)
                .is_some(),
            "weekday pill strip should expose full AccessKit name {weekday}"
        );
    }
    harness
        .get_by_role_and_label(Role::CheckBox, "Wednesday")
        .click();
    wait_until(&mut harness, |_| {
        file(&folder, path).contains("BYDAY=MO,WE")
    });

    harness
        .get_all_by_role(Role::Button)
        .find(|button| button.accesskit_node().label().as_deref() == Some("Done"))
        .unwrap()
        .click();
    settle(&mut harness);
}

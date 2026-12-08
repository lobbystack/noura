//! The Projects plugin through AccessKit: the full-page Projects
//! workspace with its sidebar list, status picker, Board | List | Files
//! view switcher, labeled board columns and cards, moving a card by
//! dragging or from the keyboard, and the lightweight inspector panel
//! beside a project's overview note.

use crate::support;
use std::path::Path;

use egui::{Key, Modifiers, Pos2, accesskit::Role, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use support::{
    kit::{Ui, focused, labels},
    press, press_with,
    scenes::{self, Scene},
    settle, wait_until,
};

fn board(harness: &Ui) -> egui_kittest::Node<'_> {
    harness.get_by_role_and_label(Role::Group, "Task board")
}

/// The labels of the cards in the column `column`, top to bottom.
fn cards(harness: &Ui, column: &str) -> Vec<String> {
    labels(
        board(harness)
            .get_by_role_and_label(Role::List, column)
            .get_all_by_role(Role::ListItem),
    )
}

fn card<'a>(harness: &'a Ui, label: &'a str) -> egui_kittest::Node<'a> {
    board(harness).get_by_role_and_label(Role::ListItem, label)
}

/// A frontmatter value of the task file at `path`.
fn property(folder: &Path, path: &str, key: &str) -> String {
    let text = std::fs::read_to_string(folder.join(path)).unwrap();
    text.lines()
        .find_map(|line| line.strip_prefix(&format!("{key}: ")))
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn a_project_opens_in_the_full_page_workspace_with_board_list_files_and_inspector() {
    let Some(Scene { mut harness, .. }) = scenes::build("projects-board") else {
        return;
    };

    // Sidebar lists Garden and has New project.
    let sidebar_projects = harness.get_by_role_and_label(Role::ListBox, "Projects");
    assert_eq!(
        labels(sidebar_projects.get_all_by_role(Role::ListBoxOption)),
        ["Garden"]
    );
    harness.get_by_role_and_label(Role::Button, "New project");

    // Full-page header has Add task, View switcher, Status picker, and More menu.
    harness.get_by_role_and_label(Role::Button, "Add task");
    let view_switcher = harness.get_by_role_and_label(Role::RadioGroup, "View");
    assert_eq!(
        labels(view_switcher.get_all_by_role(Role::RadioButton)),
        ["Board", "List", "Files"]
    );
    harness.get_by_role_and_label(Role::Button, "More");
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // Board tab shows all four status columns and cards with details.
    assert_eq!(
        labels(board(&harness).get_all_by_role(Role::List)),
        ["To do", "In progress", "Done", "Cancelled"]
    );
    assert_eq!(cards(&harness, "To do"), ["Water", "Weed"]);
    assert_eq!(cards(&harness, "In progress"), ["Rake"]);
    assert_eq!(
        card(&harness, "Weed").accesskit_node().description(),
        Some("High".into())
    );

    // Switching to List shows the project's tasks.
    harness
        .get_by_role_and_label(Role::RadioButton, "List")
        .click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::ListBox, "Project tasks")
            .is_some()
    });
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    let tasks = harness.get_by_role_and_label(Role::ListBox, "Project tasks");
    assert_eq!(
        labels(tasks.get_all_by_role(Role::ListBoxOption)),
        ["Rake", "Water", "Weed"]
    );

    // Switching to Files shows Overview, This month, Notes, and Files.
    harness
        .get_by_role_and_label(Role::RadioButton, "Files")
        .click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::ListBox, "Project notes")
            .is_some()
    });
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    let notes = harness.get_by_role_and_label(Role::ListBox, "Project notes");
    assert_eq!(labels(notes.get_all_by_role(Role::ListBoxOption)), ["Soil"]);

    // Opening the overview note shows it as a full-width normal file with an
    // inline Open project button in the header and no right-hand Properties box.
    harness
        .get_by_role_and_label(Role::Button, "Edit overview")
        .click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Document, "Note text")
            .is_some()
            && harness
                .query_by_role_and_label(Role::Button, "Open project")
                .is_some()
    });
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Properties")
            .is_none(),
        "opening a project file from Files should not force a Properties side box"
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // Clicking Open project jumps straight back to the Projects page.
    harness
        .get_by_role_and_label(Role::Button, "Open project")
        .click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::RadioGroup, "View")
            .is_some()
    });

    // Opening a task file from Files opens as a normal file with Open task.
    harness
        .state_mut()
        .app_mut()
        .open_file("tasks/Water.md", app_core::OpenAs::Kept);
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Open task")
            .is_some()
    });
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Properties")
            .is_none()
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // Toggling the docked right side panel opens it cleanly and lets you open
    // any page or file side by side.
    harness
        .get_by_role_and_label(Role::Button, "Show side panel")
        .click();
    settle(&mut harness);
    let side = harness.get_by_role_and_label(Role::Complementary, "Side panel");
    side.get_by_role_and_label(Role::Button, "Projects").click();
    wait_until(&mut harness, |harness| {
        harness
            .get_by_role_and_label(Role::Complementary, "Side panel")
            .query_by_role_and_label(Role::Tab, "Projects")
            .is_some()
    });
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // Toggling the inner side panel menu opens the active side tab's own menu
    // (the Projects sidebar here) without cluttering the panel by default.
    harness
        .get_by_role_and_label(Role::Button, "Show side panel menu")
        .click();
    settle(&mut harness);
    let menu = harness.get_by_role_and_label(Role::Navigation, "Side panel menu");
    menu.get_by_role_and_label(Role::ListBox, "Projects");
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    harness
        .get_by_role_and_label(Role::Button, "Hide side panel menu")
        .click();
    settle(&mut harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Navigation, "Side panel menu")
            .is_none()
    );

    // Dragging the side panel's left splitter resizes it and keeps the new width.
    let splitter_x = |harness: &Ui| {
        harness
            .get_all_by_role(Role::Splitter)
            .map(|node| node.rect())
            .max_by(|a, b| a.center().x.total_cmp(&b.center().x))
            .expect("side panel splitter")
    };
    let before = splitter_x(&harness);
    let grab = egui::pos2(before.center().x, before.center().y);
    drag(&mut harness, grab, grab - vec2(80.0, 0.0));
    settle(&mut harness);
    let after = splitter_x(&harness);
    let widened = before.center().x - after.center().x;
    assert!(
        widened > 50.0,
        "side panel should stay wider: before={before:?}, after={after:?}, widened={widened}"
    );
    let grab_narrow = egui::pos2(after.center().x, after.center().y);
    drag(&mut harness, grab_narrow, grab_narrow + vec2(60.0, 0.0));
    settle(&mut harness);
    let narrowed = splitter_x(&harness);
    let shrunk = narrowed.center().x - after.center().x;
    assert!(
        shrunk > 40.0,
        "side panel should stay narrower: after={after:?}, narrowed={narrowed:?}, shrunk={shrunk}"
    );

    // Clicking the side tab's close button closes it cleanly.
    harness
        .get_by_role_and_label(Role::Complementary, "Side panel")
        .get_by_role_and_label(Role::Button, "Close Projects")
        .click();
    settle(&mut harness);
    assert!(
        harness
            .get_by_role_and_label(Role::Complementary, "Side panel")
            .query_by_role_and_label(Role::Tab, "Projects")
            .is_none(),
        "clicking the side tab's close button should close it"
    );

    harness
        .get_by_role_and_label(Role::Button, "Hide side panel")
        .click();
    settle(&mut harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Complementary, "Side panel")
            .is_none()
    );
}

/// Drag from `from` to `to` in small steps, as a pointer does, and drop.
fn drag(harness: &mut Ui, from: Pos2, to: Pos2) {
    harness.hover_at(from);
    settle(harness);
    harness.drag_at(from);
    settle(harness);
    for step in 1..=4 {
        harness.hover_at(from + (to - from) * (step as f32 / 4.0));
        settle(harness);
    }
    harness.drop_at(to);
    settle(harness);
}

#[test]
fn dragging_a_card_up_its_column_writes_its_new_order() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("projects-board")
    else {
        return;
    };
    let water = std::fs::read(folder.join("tasks/Water.md")).unwrap();

    let from = card(&harness, "Weed").rect().center();
    let to = card(&harness, "Water").rect().center_top() + vec2(0.0, 4.0);
    drag(&mut harness, from, to);

    wait_until(&mut harness, |harness| {
        cards(harness, "To do") == ["Weed", "Water"]
    });
    assert!(property(&folder, "tasks/Weed.md", "kanban_order").as_str() < "a0");
    assert_eq!(property(&folder, "tasks/Weed.md", "status"), "todo");
    assert_eq!(std::fs::read(folder.join("tasks/Water.md")).unwrap(), water);
}

#[test]
fn a_cards_menu_moves_it_to_another_column_from_the_keyboard() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("projects-board")
    else {
        return;
    };
    card(&harness, "Water").focus();
    settle(&mut harness);

    press_with(&mut harness, Modifiers::SHIFT, Key::F10);

    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    let menu = harness.get_by_label("Move Water");
    assert_eq!(
        labels(menu.get_all_by_role(Role::Button)),
        [
            "Move up",
            "Move down",
            "To do",
            "In progress",
            "Done",
            "Cancelled"
        ]
    );
    assert_eq!(focused(&harness).as_deref(), Some("Move down"));
    press(&mut harness, Key::ArrowDown);
    press(&mut harness, Key::ArrowDown);
    assert_eq!(focused(&harness).as_deref(), Some("Done"));
    press(&mut harness, Key::Enter);

    wait_until(&mut harness, |harness| cards(harness, "Done") == ["Water"]);
    assert_eq!(property(&folder, "tasks/Water.md", "status"), "done");
    assert_eq!(cards(&harness, "To do"), ["Weed"]);
}

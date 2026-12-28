//! The Projects plugin through AccessKit: the full-page Projects
//! workspace with its sidebar list, status picker, Board | List | Files
//! view switcher, labeled board columns and cards, moving a card by
//! dragging or from the keyboard, and the lightweight inspector panel
//! beside a project's overview note.

use crate::support;
use std::path::Path;

use app_core::LanguageChoice;
use egui::{Event, Key, Modifiers, Pos2, accesskit::Role, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use support::{
    files::project,
    kit::{Ui, focused, labels},
    painted::{dot, start_of, text_start},
    plugins::{PROJECTS, TASKS},
    press, press_with,
    scenes::{self, Draw, Scene, Stage, open_rail_page},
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

    // Sidebar lists Garden.
    let sidebar_projects = harness.get_by_role_and_label(Role::ListBox, "Projects");
    assert_eq!(
        labels(sidebar_projects.get_all_by_role(Role::ListBoxOption)),
        ["Garden"]
    );

    // Full-page header has Add task, View switcher, Status picker, and More
    // menu. New project is the sidebar's.
    assert!(
        page(&harness)
            .query_by_role_and_label(Role::Button, "New project")
            .is_none()
    );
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
        .get_by_role_and_label(Role::Button, "Show side panel navigation")
        .click();
    settle(&mut harness);
    let menu = harness.get_by_role_and_label(Role::Navigation, "Side panel navigation");
    menu.get_by_role_and_label(Role::ListBox, "Projects");
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    harness
        .get_by_role_and_label(Role::Button, "Hide side panel navigation")
        .click();
    settle(&mut harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Navigation, "Side panel navigation")
            .is_none()
    );

    // Dragging the side panel's left splitter resizes it and keeps the new width.
    // Widen the window past the default 1000 px so the side panel has room
    // to grow without infringing on MIN_CENTER_WIDTH.
    harness.set_size(vec2(1280.0, 700.0));
    settle(&mut harness);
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

/// The page in the active tab, in any language.
fn page(harness: &Ui) -> egui_kittest::Node<'_> {
    harness
        .query_by_role_and_label(Role::Region, "Document")
        .unwrap_or_else(|| harness.get_by_role_and_label(Role::Region, "Documento"))
}

/// The page's title.
fn title(harness: &Ui) -> Option<String> {
    harness
        .query_by_role_and_label(Role::Region, "Document")?
        .query_all_by_role(Role::Heading)
        .next()?
        .accesskit_node()
        .label()
}

/// A workspace holding a project of each name in `projects`, with Tasks
/// and Projects on, on the Projects page with the sidebar hidden.
fn projects_without_sidebar(projects: &[&str]) -> Option<Scene> {
    let stage = Stage::workspace("Garden");
    for (index, name) in projects.iter().enumerate() {
        stage.write(
            &format!("projects/{name}/{name}.md"),
            &project(&index.to_string(), "Overview.\n"),
        );
    }
    stage.install(&[TASKS, PROJECTS], true)?;
    let mut scene = stage.draw(Draw::Test);
    let ready = projects.first().copied().unwrap_or("Projects");
    open_rail_page(&mut scene.harness, "Projects", Role::Heading, ready);
    scene
        .harness
        .get_by_role_and_label(Role::Button, "Hide sidebar")
        .click();
    settle(&mut scene.harness);
    Some(scene)
}

/// Type `Orchard` in the open name field and create it.
fn name_orchard(harness: &mut Ui) {
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::TextInput, "New project name")
            .is_some_and(|field| field.is_focused())
    });
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    harness.event(egui::Event::Text("Orchard".to_owned()));
    settle(harness);
    press(harness, Key::Enter);
    wait_until(harness, |harness| {
        title(harness).as_deref() == Some("Orchard")
    });
}

/// Without a project there's no list in the sidebar, so the page offers New
/// project itself, whether the sidebar shows or not.
#[test]
fn the_empty_page_offers_new_project() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = projects_without_sidebar(&[])
    else {
        return;
    };
    page(&harness)
        .get_by_role_and_label(Role::Button, "New project")
        .click();
    name_orchard(&mut harness);
    assert!(folder.join("Projects/Orchard/Orchard.md").exists());
    // Now it has a project, so New project is under it in the sidebar.
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "New project")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "Show sidebar")
        .click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "New project")
            .is_some()
    });
}

/// New project shows a hidden sidebar, where its name field is.
#[test]
fn the_new_project_command_shows_a_hidden_sidebar() {
    for projects in [&["Garden"][..], &["Garden", "Kitchen"]] {
        let Some(Scene {
            mut harness,
            folder,
            ..
        }) = projects_without_sidebar(projects)
        else {
            return;
        };
        assert!(!harness.state().app().layout().sidebar_shown);
        press_with(&mut harness, Modifiers::COMMAND, Key::K);
        harness
            .get_by_role_and_label(Role::TextInput, "Search")
            .type_text("New project");
        settle(&mut harness);
        press(&mut harness, Key::Enter);
        name_orchard(&mut harness);
        assert!(harness.state().app().layout().sidebar_shown);
        assert!(folder.join("projects/Orchard/Orchard.md").exists());

        // Hidden again, it stays hidden while you work on the page.
        harness
            .get_by_role_and_label(Role::Button, "Hide sidebar")
            .click();
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::Button, "Add task")
            .click();
        settle(&mut harness);
        assert!(!harness.state().app().layout().sidebar_shown);
    }
}

/// New project looks and works as New list and New calendar do: under the
/// last row, as far from it and from the edge, with its name field between.
#[test]
fn new_project_sits_in_the_sidebar_as_new_list_and_new_calendar_do() {
    let mut places = Vec::new();
    for (scene, new, name) in [
        ("tasks-page", "New list", "List name"),
        ("calendar-page", "New calendar", "Calendar name"),
        ("projects-board", "New project", "New project name"),
    ] {
        let Some(Scene {
            mut harness,
            folder,
            ..
        }) = scenes::build(scene)
        else {
            return;
        };
        if scene == "tasks-page" {
            std::fs::create_dir_all(folder.join("tasks/Groceries")).unwrap();
            wait_until(&mut harness, |harness| {
                harness
                    .query_by_role_and_label(Role::ListBoxOption, "Groceries")
                    .is_some()
            });
        }
        let rows = |harness: &Ui| {
            let new = harness.get_by_role_and_label(Role::Button, new).rect();
            let last = harness
                .query_all_by_role(Role::ListBoxOption)
                .map(|row| row.rect())
                .filter(|row| row.bottom() <= new.top() + 1.0 && row.x_range().contains(new.left()))
                .max_by(|a, b| a.bottom().total_cmp(&b.bottom()))
                .expect("a row above it");
            (last, new)
        };
        let (last, button) = rows(&harness);
        let mut place = vec![
            button.left() - last.left(),
            button.top() - last.bottom(),
            button.height(),
            text_start(&harness, button) - button.left(),
        ];
        harness.get_by_role_and_label(Role::Button, new).click();
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::TextInput, name)
                .is_some_and(|field| field.is_focused())
        });
        settle(&mut harness);
        let (last, button) = rows(&harness);
        let field = harness.get_by_role_and_label(Role::TextInput, name).rect();
        place.extend([
            field.left() - last.left(),
            field.top() - last.bottom(),
            field.width(),
            button.top() - field.bottom(),
        ]);
        places.push((new, place));
    }
    // A new calendar is named in a row of its own, which already has its
    // color, so only its button compares.
    for (index, compared) in [(1, 4), (2, 8)] {
        for (found, wanted) in places[index].1.iter().zip(&places[0].1).take(compared) {
            assert!((found - wanted).abs() <= 0.6, "{places:#?}");
        }
    }
}

/// A status has a dot, on its button and in its menu, where the sidebar's
/// rows have theirs. A priority keeps its flag. Their names start at the
/// same place.
#[test]
fn a_status_has_a_dot_and_a_priority_a_flag() {
    let Some(Scene { mut harness, .. }) = scenes::build("projects-board") else {
        return;
    };
    let garden = harness
        .get_by_role_and_label(Role::ListBoxOption, "Garden")
        .rect();
    let in_sidebar = dot(&harness, garden).expect("Garden has its dot") - garden.left();
    let status = harness.get_by_role_and_label(Role::Button, "Status").rect();
    let on_button = dot(&harness, status).expect("the status has a dot") - status.left();
    let status_text = text_start(&harness, status) - status.left();
    assert!((on_button - 16.0).abs() <= 0.6, "{on_button}");
    harness
        .get_by_role_and_label(Role::Button, "Status")
        .click();
    settle(&mut harness);
    let mut names = Vec::new();
    for name in ["Planned", "Active", "On hold", "Completed", "Cancelled"] {
        let row = harness
            .get_by_role_and_label(Role::MenuItemRadio, name)
            .rect();
        let dot = dot(&harness, row).unwrap_or_else(|| panic!("{name} has no dot"));
        assert!((dot - row.left() - in_sidebar).abs() <= 0.6, "{name}");
        names.push(start_of(&harness, row, name).expect(name) - row.left());
    }

    let Some(Scene { mut harness, .. }) = scenes::build("tasks-page") else {
        return;
    };
    harness
        .get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::ListBoxOption, "Read the manual")
        .click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Priority")
        .click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::MenuItemRadio, "High")
        .click();
    settle(&mut harness);
    let priority = harness
        .get_by_role_and_label(Role::Button, "Priority")
        .rect();
    assert_eq!(dot(&harness, priority), None);
    let priority_text = text_start(&harness, priority) - priority.left();
    assert!(
        (priority_text - status_text).abs() <= 0.6,
        "{priority_text}"
    );
    harness
        .get_by_role_and_label(Role::Button, "Priority")
        .click();
    settle(&mut harness);
    for name in ["Urgent", "High", "Low"] {
        let row = harness
            .get_by_role_and_label(Role::MenuItemRadio, name)
            .rect();
        assert_eq!(dot(&harness, row), None, "{name}");
        names.push(start_of(&harness, row, name).expect(name) - row.left());
    }
    assert!(
        names.iter().all(|name| (name - names[0]).abs() <= 0.6),
        "{names:?}"
    );
}

/// An empty page wraps its text to the smallest window, so it doesn't
/// scroll sideways.
#[test]
fn an_empty_page_stays_put_sideways_in_the_smallest_window() {
    let stage = Stage::workspace("Garden");
    if stage.install(&[TASKS, PROJECTS], true).is_none() {
        return;
    }
    let Scene { mut harness, .. } = stage.draw(Draw::Test);
    harness.set_size(vec2(640.0, 420.0));
    settle(&mut harness);
    open_rail_page(&mut harness, "Projects", Role::Heading, "Projects");
    settle(&mut harness);
    let place = |harness: &Ui| {
        page(harness)
            .get_by_role_and_label(Role::Heading, "Projects")
            .rect()
            .left()
    };
    let before = place(&harness);
    harness.event(Event::PointerMoved(page(&harness).rect().center()));
    harness.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(-200.0, 0.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    settle(&mut harness);
    assert_eq!(place(&harness), before);
}

/// A long project title is cut short with an ellipsis instead of running
/// under the header's controls at a narrow width.
#[test]
fn a_long_project_title_truncates_before_the_header_controls() {
    let title = "Lancement de l'application mobile";
    let stage = Stage::workspace("Garden");
    stage.write(
        &format!("projects/{title}/{title}.md"),
        &project("h", "Overview.\n"),
    );
    if stage.install(&[TASKS, PROJECTS], true).is_none() {
        return;
    }
    let Scene { mut harness, .. } = stage.draw(Draw::Test);
    harness.set_size(vec2(900.0, 700.0));
    settle(&mut harness);
    open_rail_page(&mut harness, "Projects", Role::Heading, title);
    settle(&mut harness);

    let heading = page(&harness).get_by_role_and_label(Role::Heading, title);
    let title_rect = heading.rect();
    let font = app_ui::theme::font(
        &harness.ctx,
        app_ui::theme::LARGE_TITLE_SIZE,
        app_ui::theme::Weight::Semibold,
    );
    let full_width = harness.ctx.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(title.to_owned(), font, egui::Color32::WHITE)
            .size()
            .x
    });
    assert!(
        title_rect.width() < full_width,
        "the title {title_rect:?} should be cut short from its full width {full_width}"
    );
    let mut controls = vec![
        harness
            .get_by_role_and_label(Role::Button, "Add task")
            .rect(),
        harness.get_by_role_and_label(Role::Button, "More").rect(),
        harness.get_by_role_and_label(Role::Button, "Status").rect(),
    ];
    // The row of views is a menu here.
    controls.push(harness.get_by_role_and_label(Role::Button, "View").rect());
    for control in controls {
        assert!(
            !title_rect.intersects(control),
            "the title {title_rect:?} overlaps control {control:?}"
        );
    }
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

/// New project in the command palette opens Projects with the name field
/// ready.
#[test]
fn new_project_in_the_command_palette_opens_projects_with_the_name_field_ready() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("projects-board")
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
        .type_text("New project");
    settle(&mut harness);
    press(&mut harness, Key::Enter);

    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::TextInput, "New project name")
            .is_some_and(|field| field.is_focused())
    });
    harness.event(egui::Event::Text("Orchard".to_owned()));
    settle(&mut harness);
    press(&mut harness, Key::Enter);
    wait_until(&mut harness, |_| {
        folder.join("projects/Orchard/Orchard.md").exists()
    });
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

/// Only the button that took a card drops it.
#[test]
fn another_button_during_a_drag_doesnt_drop_the_card() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("projects-board")
    else {
        return;
    };
    let weed = std::fs::read(folder.join("tasks/Weed.md")).unwrap();
    let from = card(&harness, "Weed").rect().center();
    let to = card(&harness, "Water").rect().center_top() + vec2(0.0, 4.0);
    harness.hover_at(from);
    harness.drag_at(from);
    settle(&mut harness);
    harness.hover_at(to);
    settle(&mut harness);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: to,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        settle(&mut harness);
    }
    assert_eq!(std::fs::read(folder.join("tasks/Weed.md")).unwrap(), weed);
    harness.drop_at(to);
    wait_until(&mut harness, |harness| {
        cards(harness, "To do") == ["Weed", "Water"]
    });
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
        labels(menu.get_all_by_role(Role::MenuItem)),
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

#[test]
fn sidebar_project_menu_renames_and_opens_delete_confirmation() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("projects-board")
    else {
        return;
    };
    let sidebar_projects = harness.get_by_role_and_label(Role::ListBox, "Projects");
    sidebar_projects
        .get_by_role_and_label(Role::ListBoxOption, "Garden")
        .click_secondary();
    settle(&mut harness);

    let menu = harness.get_by_label("Project options");
    assert_eq!(
        labels(menu.get_all_by_role(Role::MenuItem)),
        ["Open overview note", "Rename", "Delete"]
    );
    menu.get_by_role_and_label(Role::MenuItem, "Rename").click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::TextInput, "Project name")
            .is_some_and(|field| field.is_focused())
    });
    harness
        .get_by_role_and_label(Role::TextInput, "Project name")
        .type_text(" Yard");
    settle(&mut harness);
    press(&mut harness, Key::Enter);
    wait_until(&mut harness, |harness| {
        harness
            .get_by_role_and_label(Role::ListBox, "Projects")
            .query_by_role_and_label(Role::ListBoxOption, "Garden Yard")
            .is_some()
    });
    assert!(folder.join("projects/Garden/Garden Yard.md").exists());
    assert!(!folder.join("projects/Garden/Garden.md").exists());

    // Delete from the sidebar menu asks in a popover, which moves nothing
    // on the page.
    let place = board(&harness).rect();
    harness
        .get_by_role_and_label(Role::ListBox, "Projects")
        .get_by_role_and_label(Role::ListBoxOption, "Garden Yard")
        .click_secondary();
    settle(&mut harness);
    harness
        .get_by_label("Project options")
        .get_by_role_and_label(Role::MenuItem, "Delete")
        .click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Delete project")
            .is_some()
    });
    let asks = |harness: &Ui| {
        harness
            .query_by_role_and_label(Role::Dialog, "Delete this project?")
            .is_some()
    };
    settle(&mut harness);
    assert!(asks(&harness));
    assert_eq!(board(&harness).rect(), place);

    // Escape closes it, and so does going to another page.
    press(&mut harness, Key::Escape);
    wait_until(&mut harness, |harness| !asks(harness));
    let more = |harness: &mut Ui| {
        harness.get_by_role_and_label(Role::Button, "More").click();
        settle(harness);
        let item = harness.get_by_role_and_label(Role::MenuItem, "Delete project");
        let pressed = item.rect().center();
        item.click();
        wait_until(harness, asks);
        settle(harness);
        // A second click where the item was deletes nothing.
        let delete = harness.get_by_role_and_label(Role::Button, "Delete project");
        assert!(!delete.rect().contains(pressed), "{pressed:?}");
    };
    more(&mut harness);
    for page in [app_core::FILES_PAGE, "plugin:projects:projects"] {
        harness
            .state_mut()
            .app_mut()
            .open_page(page, app_core::OpenAs::Preview);
        settle(&mut harness);
    }
    assert!(!asks(&harness));
    assert!(folder.join("projects/Garden/Garden Yard.md").exists());
}

/// The board reaches the page's bottom, and its columns narrow so
/// Cancelled shows too.
#[test]
fn a_board_fills_the_page_and_shows_every_column() {
    let Some(Scene { mut harness, .. }) = scenes::build("projects-board") else {
        return;
    };
    harness.set_size(vec2(1240.0, 800.0));
    settle(&mut harness);
    let column = |name: &str| {
        board(&harness)
            .get_by_role_and_label(Role::List, name)
            .rect()
    };
    let last = column("Cancelled");
    assert!(last.right() <= 1240.0, "{last:?}");
    assert!(last.bottom() > 740.0, "{last:?}");
    assert!(last.bottom() <= 800.0, "{last:?}");
}

/// With the sidebar and the side panel open in a window 1200 points wide,
/// the header's controls fold before the project's title is cut short.
#[test]
fn a_projects_title_stays_whole_beside_the_side_panel() {
    for (language, title, view, more) in [
        (LanguageChoice::En, "Community garden", "View", "More"),
        (LanguageChoice::Fr, "Jardin partagé", "Vue", "Plus"),
        (LanguageChoice::Es, "Huerto vecinal", "Vista", "Más"),
    ] {
        let stage = Stage::workspace("Garden");
        stage.write(
            &format!("projects/{title}/{title}.md"),
            &project("h", "Overview.\n"),
        );
        if stage.install(&[TASKS, PROJECTS], true).is_none() {
            return;
        }
        let Scene { mut harness, .. } = stage.draw(Draw::Test);
        open_rail_page(&mut harness, "Projects", Role::Heading, title);
        harness.set_size(vec2(1200.0, 800.0));
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::Button, "Show side panel")
            .click();
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Complementary, "Side panel")
                .is_some_and(|panel| panel.rect().width() > 300.0)
        });
        harness.state_mut().app_mut().set_language(language);
        wait_until(&mut harness, |harness| {
            page(harness)
                .query_by_role_and_label(Role::Button, more)
                .is_some()
        });
        settle(&mut harness);

        let heading = page(&harness)
            .get_by_role_and_label(Role::Heading, title)
            .rect();
        let elided = painted_large(&harness, title);
        assert_eq!(elided, Some(false), "{language:?} cuts {title} short");
        let page = page(&harness).rect();
        assert!(page.width() < 560.0, "{page:?}");
        let view = harness
            .query_by_role_and_label(Role::Button, view)
            .unwrap_or_else(|| harness.get_by_role_and_label(Role::RadioGroup, view));
        let rest = page_node_rect(&harness, more);
        for control in [rest, view.rect()] {
            assert!(page.contains_rect(control), "{language:?} {control:?}");
            assert!(!heading.intersects(control), "{language:?} {control:?}");
        }
        assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    }
}

/// Where the button `name` of the page is.
fn page_node_rect(harness: &Ui, name: &str) -> egui::Rect {
    page(harness)
        .get_by_role_and_label(Role::Button, name)
        .rect()
}

/// The app's own words follow its language: the search bar, the Files page
/// and an empty side panel.
#[test]
fn the_window_around_a_page_is_translated() {
    let Some(Scene { mut harness, .. }) = scenes::build("projects-board") else {
        return;
    };
    harness.set_size(vec2(1200.0, 800.0));
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Show side panel")
        .click();
    for (language, search, open, panel, files) in [
        (
            LanguageChoice::En,
            "Search",
            "Open a page",
            "Side panel",
            "Files",
        ),
        (
            LanguageChoice::Fr,
            "Rechercher",
            "Ouvrir une page",
            "Panneau latéral",
            "Fichiers",
        ),
        (
            LanguageChoice::Es,
            "Buscar",
            "Abrir una página",
            "Panel lateral",
            "Archivos",
        ),
    ] {
        harness.state_mut().app_mut().set_language(language);
        wait_until(&mut harness, |harness| {
            harness.query_by_label(open).is_some()
        });
        harness.get_by_role_and_label(Role::Button, search);
        let side = harness.get_by_role_and_label(Role::Complementary, panel);
        side.get_by_role_and_label(Role::Button, files);
    }
}

/// Whether the page title `text` shows cut short, once it's painted.
fn painted_large(harness: &Ui, text: &str) -> Option<bool> {
    fn find(shape: &egui::Shape, text: &str) -> Option<bool> {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| find(shape, text)),
            egui::Shape::Text(shape)
                if shape.galley.job.text == text
                    && shape.galley.job.sections.iter().any(|section| {
                        section.format.font_id.size == app_ui::theme::LARGE_TITLE_SIZE
                    }) =>
            {
                Some(shape.galley.elided)
            }
            _ => None,
        }
    }
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| find(&clipped.shape, text))
}

/// While the columns are wider than the page, the board's scroll bar has
/// room of its own under them.
#[test]
fn the_boards_scroll_bar_stays_clear_of_its_cards() {
    let Some(Scene { mut harness, .. }) = scenes::build("projects-board") else {
        return;
    };
    let below = |harness: &Ui| {
        let column = board(harness)
            .get_all_by_role(Role::List)
            .map(|column| column.rect().bottom())
            .fold(0.0, f32::max);
        board(harness).rect().bottom() - column
    };
    harness.set_size(vec2(1700.0, 700.0));
    settle(&mut harness);
    assert!(below(&harness) < 1.0, "{}", below(&harness));
    let page = board(&harness).rect().bottom();
    harness.set_size(vec2(900.0, 700.0));
    settle(&mut harness);
    assert!(below(&harness) >= 10.0, "{}", below(&harness));
    // That room is the board's own, so the page doesn't scroll down.
    let narrow = board(&harness).rect().bottom();
    assert!((narrow - page).abs() < 1.0, "{narrow} {page}");
}

/// The menu the views fold into picks a view as the row does.
#[test]
fn the_folded_views_still_switch_the_page() {
    let Some(Scene { mut harness, .. }) = scenes::build("projects-board") else {
        return;
    };
    harness.set_size(vec2(760.0, 700.0));
    settle(&mut harness);
    harness.get_by_role_and_label(Role::Button, "View").click();
    settle(&mut harness);
    harness.get_by_label("List").click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Group, "Task board")
            .is_none()
    });
}
